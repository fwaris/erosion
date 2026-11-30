use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Contact,
    Copy,
    Paste,
    Haptic,
    Verify,
    Save,
    Read,
    Delete,
    Protect,
}

impl Action {
    fn button(self) -> (&'static str, &'static str) {
        match self {
            Self::Contact => ("pick-contact", "Choose a contact"),
            Self::Copy => ("copy", "Copy “Gallery sample”"),
            Self::Paste => ("paste", "Paste from clipboard"),
            Self::Haptic => ("haptic", "Play firm haptic"),
            Self::Verify => ("unlock", "Verify identity"),
            Self::Save => ("store", "Save sample"),
            Self::Read => ("read", "Read sample"),
            Self::Delete => ("delete", "Delete sample"),
            Self::Protect => ("protect", "Save with authentication"),
        }
    }

    fn operation(self) -> Operation {
        let key = || "gallery-example".to_owned();
        match self {
            Self::Contact => erosion_contact_picker::operation(),
            Self::Copy => Operation::ClipboardWrite {
                text: "Gallery sample".into(),
            },
            Self::Paste => Operation::ClipboardRead,
            Self::Haptic => Operation::Haptic {
                feedback: Feedback::Firm,
            },
            Self::Verify => Operation::VerifyDeviceOwner,
            Self::Read => Operation::SecretGet { key: key() },
            Self::Delete => Operation::SecretDelete { key: key() },
            Self::Save | Self::Protect => Operation::SecretSet {
                key: key(),
                value: "Gallery sample".into(),
                protected: matches!(self, Self::Protect),
            },
        }
    }

    fn result(self, outcome: Outcome) -> String {
        match (self, outcome) {
            (Self::Contact, result) => return match erosion_contact_picker::result(result) {
                Ok(name) => format!("Selected contact: {name}"),
                Err(error) => error.to_string(),
            },
            (Self::Copy, Outcome::Completed) => "Copied “Gallery sample”.",
            (Self::Paste, Outcome::Text { value }) if value.is_empty() => {
                "No text on the clipboard."
            }
            (Self::Paste, Outcome::Text { value }) => return format!("Clipboard text: {value}"),
            (Self::Haptic, Outcome::Completed) => "Haptic request completed.",
            (Self::Verify, Outcome::Completed) => "Identity verified.",
            (Self::Verify, Outcome::Denied) => "Identity verification denied.",
            (Self::Verify, Outcome::SetupRequired) => "Set up a screen lock in device settings, then try again.",
            (Self::Verify, Outcome::Unavailable) => "Device verification is unavailable right now.",
            (Self::Haptic, Outcome::Unavailable) => "Check that touch vibration is enabled on this device.",
            (Self::Save, Outcome::Completed) => "Sample saved.",
            (Self::Protect, Outcome::Completed) => "Sample saved with authentication.",
            (Self::Read, Outcome::Text { value }) => return format!("Stored value: {value}"),
            (Self::Read, Outcome::Unavailable) => "No stored value returned.",
            (Self::Delete, Outcome::Completed) => "Sample deleted.",
            (_, Outcome::Canceled) => "Request canceled.",
            (_, Outcome::Denied) => "Request denied.",
            (_, Outcome::Unavailable) => "Unavailable on this device.",
            (_, Outcome::Busy) => "Device is busy. Try again.",
            _ => "Request failed.",
        }
        .into()
    }
}

struct Demo {
    key: &'static str,
    title: &'static str,
    instruction: &'static str,
    actions: &'static [Action],
}
const DEMOS: [Demo; 5] = [
    Demo { key: "clipboard", title: "Clipboard", instruction: "Copy the sample, then paste to see what the clipboard contains.", actions: &[Action::Copy, Action::Paste] },
    Demo { key: "haptics", title: "Haptic feedback", instruction: "On a physical phone, feel one firm tap.", actions: &[Action::Haptic] },
    Demo { key: "authentication", title: "Device authentication", instruction: "Use your biometric or screen lock in the system prompt.", actions: &[Action::Verify] },
    Demo { key: "storage", title: "Secure storage", instruction: "Save, read, then delete the sample. A protected sample requires authentication when you read it.", actions: &[Action::Save, Action::Read, Action::Delete, Action::Protect] },
    Demo { key: "contact", title: "Contact picker", instruction: "Choose one contact to display their name for this visit.", actions: &[Action::Contact] },
];

#[derive(Default)]
enum Status {
    #[default]
    Idle,
    Pending {
        id: u64,
        action: Action,
    },
    Ready(String),
}

#[derive(Default)]
pub(super) struct Devices {
    battery_watch: Option<erosion_ui::commands::Handle>,
    battery_status: String,
    statuses: [Status; DEMOS.len()],
}

impl Devices {
    pub(super) fn start_battery(&mut self, commands: &mut erosion_ui::commands::Commands<Msg>) {
        if self.battery_watch.is_none() {
            self.battery_status = "Waiting for a reading…".into();
            self.battery_watch = Some(commands.subscribe(erosion_battery_monitor::WatchBattery, Msg::Battery));
        }
    }
    pub(super) fn stop_battery(&mut self, commands: &mut erosion_ui::commands::Commands<Msg>) {
        if let Some(handle) = self.battery_watch.take() { commands.cancel(handle); }
        self.battery_status = "Stopped".into();
    }
    pub(super) fn battery_event(&mut self, event: erosion_ui::commands::StreamEvent<erosion_battery_monitor::BatteryReading, String>) {
        use erosion_ui::commands::StreamEvent;
        self.battery_status = match event {
            StreamEvent::Next(reading) => {
                let percent = reading.percent.map_or_else(|| "Unknown charge level".into(), |p| format!("{p}%"));
                let state = match reading.charging { Some(true) => "charging", Some(false) => "on battery", None => "charging state unknown" };
                format!("{percent} · {state}")
            }
            StreamEvent::Finished => { self.battery_watch = None; "Monitoring finished".into() }
            StreamEvent::Failed(error) => { self.battery_watch = None; format!("Battery monitor stopped ({error:?})") }
        };
    }

    pub(super) fn request(&mut self, action: Action, next_id: &mut u64) -> Effect {
        let section = DEMOS.iter().position(|demo| demo.actions.contains(&action))
            .expect("every action belongs to a device example");
        *next_id += 1;
        self.statuses[section] = Status::Pending { id: *next_id, action };
        Effect::Capability { id: *next_id, request: action.operation() }
    }

    pub(super) fn complete(&mut self, id: u64, outcome: Outcome) {
        for status in &mut self.statuses {
            if let Status::Pending {
                id: pending,
                action,
            } = *status
            {
                if pending == id {
                    *status = Status::Ready(action.result(outcome));
                    return;
                }
            }
        }
    }

    pub(super) fn detach(&mut self) {
        self.battery_watch = None;
        self.battery_status.clear();
        for status in &mut self.statuses {
            if matches!(status, Status::Pending { action: Action::Contact, .. }) {
                *status = Status::Ready("Selection interrupted.".into());
            }
        }
    }

    pub(super) fn close(&mut self, effects: &mut Vec<Effect>) {
        for status in &mut self.statuses {
            if let Status::Pending { id, .. } = std::mem::take(status) {
                effects.push(Effect::CancelCapability { id });
            }
        }
    }

    pub(super) fn view(&self) -> d::ViewNode<Msg> {
        view! { d::scroll("utilities").flexible() {
            d::column("battery").surface().rounded(12).padding(12) {
                text("battery-title", "Battery monitor", Role::Title);
                text("battery-hint", "Start monitoring to see the charge level and changes in charging state.", Role::Secondary);
                d::flow("battery-actions", 8) {
                    d::button("battery-start", "Start").on_press(Msg::StartBattery);
                    d::button("battery-stop", "Stop").on_press(Msg::StopBattery);
                }
                text("battery-result", if self.battery_status.is_empty() { "Stopped" } else { self.battery_status.as_str() }, Role::Body);
            }
            for (demo, status) in DEMOS.iter().zip(&self.statuses) {
                d::column(demo.key).surface().rounded(12).padding(12) {
                    text(&format!("{}-title", demo.key), demo.title, Role::Title);
                    text(&format!("{}-hint", demo.key), demo.instruction, Role::Secondary);
                    d::flow(&format!("{}-actions", demo.key), 8) {
                        for &action in demo.actions {
                            let (key, label) = action.button();
                            d::button(key, label).on_press(Msg::Device(action));
                        }
                    }
                    let message = match status {
                        Status::Idle => None,
                        Status::Pending { .. } => Some("Waiting for device…"),
                        Status::Ready(message) => Some(message.as_str()),
                    };
                    if let Some(message) = message {
                        text(&format!("{}-result", demo.key), message, Role::Body);
                    }
                }
            }
        }}
    }
}
