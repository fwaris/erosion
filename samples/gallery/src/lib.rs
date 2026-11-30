mod catalog;
mod plugin_controls;
mod device;
mod layout;
mod projects;
mod monitor;
#[cfg(feature = "charts")]
mod static_charts;

use erosion_ui::{
    app::ErosionApp,
    capabilities::{Feedback, Operation, Outcome},
    declarative::{self as d, ViewScreen},
    design::{
        Draw, Easing, Feedback as MotionFeedback, Motion, Point, PointerPhase, Role, Style,
        WidthClass,
    },
    runtime::{Effect, Navigation, Routes, Transition},
    ui, view,
    widgets::{column, flow, overlay, row, scroll, text, ViewModifiers},
    Control, HostEvent, Item, Node,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy)]
enum Exhibit {
    Index,
    Modal,
    Device,
    Inputs,
    Layout,
    List,
    Motion,
    Video,
    Ink,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    blue: bool,
    draft: String,
    checked: bool,
    slider: u16,
    date: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            blue: false,
            draft: String::new(),
            checked: false,
            slider: 35,
            date: "2026-01-01".into(),
        }
    }
}

enum Page {
    Plugins(plugin_controls::Model),
    #[cfg(feature = "charts")]
    StaticCharts,
    Monitor(monitor::Dashboard),
    Gallery(Exhibit),
    Projects(projects::Page),
}

#[derive(Clone)]
enum Msg {
    OpenPlugins,
    Plugins(plugin_controls::Msg),
    Open(Exhibit),
    OpenProjects,
    OpenMonitor,
    #[cfg(feature = "charts")]
    OpenStaticCharts,
    ToggleFeed,
    #[cfg(feature = "charts")]
    Chart(monitor::history::Action),
    QuoteBatch(u64, monitor::Quotes),
    Projects(projects::Msg),
    ChangeAccent,
    Search(String),
    Filter(String),
    Name(String),
    Date(String),
    Toggle(bool),
    Slide(u16),
    Pick(u32),
    Draw(PointerPhase, Vec<Point>),
    Clear,
    StartBattery,
    StopBattery,
    Battery(erosion_ui::commands::StreamEvent<erosion_battery_monitor::BatteryReading, String>),
    Device(device::Action),
    PresentModal,
    Dismiss,
    Count,
    Pulse,
    Shake,
    Animate,
    MotionDraft(String),
    Insert,
    Remove,
    Reorder,
}

struct Gallery {
    accent_file: Option<std::path::PathBuf>,
    request_id: u64,
    effects: Vec<Effect>,
    commands: erosion_ui::commands::Commands<Msg>,
    devices: device::Devices,
    width: WidthClass,
    nav: Routes<Page>,
    feed: monitor::Feed,
    projects: projects::Records,
    settings: Settings,
    search: String,
    filter: String,
    rows: Vec<u32>,
    next: u32,
    selected: Option<u32>,
    moved: bool,
    motion_draft: String,
    feedback_event: u64,
    shake: bool,
    count: u32,
    ink: Vec<Vec<Point>>,
    drawing: Option<Vec<Point>>,
}

impl Gallery {
    pub fn open(directory: std::path::PathBuf, snapshot: Option<Value>) -> Self {
        let mut gallery = Self::new(snapshot);
        let file = directory.join("gallery-accent.json");
        if let Some(blue) = erosion_ui::runtime::restore::<Option<bool>>(&file) {
            gallery.settings.blue = blue;
        }
        gallery.accent_file = Some(file);
        gallery
    }

    pub fn new(snapshot: Option<Value>) -> Self {
        Self {
            width: WidthClass::Compact,
            accent_file: None,
            request_id: 0,
            effects: vec![],
            commands: Default::default(),
            devices: device::Devices::default(),
            feed: monitor::Feed::default(),
            nav: Routes::new(Page::Gallery(Exhibit::Index)),
            projects: projects::Records::default(),
            settings: snapshot
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default(),
            search: String::new(),
            filter: String::new(),
            rows: (1..=1000).collect(),
            next: 1001,
            selected: None,
            moved: false,
            motion_draft: String::new(),
            feedback_event: 0,
            shake: false,
            count: 0,
            ink: vec![],
            drawing: None,
        }
    }
}

impl ErosionApp for Gallery {
    type Msg = Msg;
    fn commands(&mut self) -> Option<&mut erosion_ui::commands::Commands<Msg>> { Some(&mut self.commands) }
    fn on_attach(&mut self, sender: erosion_ui::app::AppSender<Msg>) {
        self.feed.sender = Some(sender);
        self.feed.reconcile(self.nav.current_mut());
    }
    fn on_detach(&mut self) {
        self.devices.detach();
        self.feed.sender = None;
        self.feed.foreground = false;
        self.feed.reconcile(self.nav.current_mut());
    }
    fn effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }
    fn snapshot(&self) -> Value {
        serde_json::to_value(&self.settings).unwrap()
    }
    fn navigation(&self) -> Navigation {
        self.nav.navigation()
    }
    fn on_host_event(&mut self, event: HostEvent) {
        match event {
            HostEvent::CapabilityResult { id, outcome } => self.devices.complete(id, outcome),
            HostEvent::Lifecycle { foreground } => self.feed.foreground = foreground,
            HostEvent::WindowResized { width } => self.width = WidthClass::from_width(width),
            HostEvent::Back => {
                self.drawing = None;
                if matches!(self.nav.current(), Page::Gallery(Exhibit::Device)) {
                    self.devices.stop_battery(&mut self.commands);
                    self.devices.close(&mut self.effects);
                }
                self.nav.pop();
            }
            _ => {}
        }
        self.feed.reconcile(self.nav.current_mut());
    }
    fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Search(value) => self.search = value,
            Msg::Filter(value) => self.filter = value,
            Msg::Name(value) => self.settings.draft = value,
            Msg::Date(value) => self.settings.date = value,
            Msg::MotionDraft(value) => self.motion_draft = value,
            Msg::Toggle(value) => self.settings.checked = value,
            Msg::Slide(value) => self.settings.slider = value.min(100),
            Msg::Pick(id) => self.selected = Some(id),
            Msg::Draw(phase, points) => match phase {
                PointerPhase::Begin => self.drawing = Some(points),
                PointerPhase::Move => {
                    if let Some(stroke) = &mut self.drawing {
                        stroke.extend(points);
                    }
                }
                PointerPhase::End => {
                    if let Some(mut stroke) = self.drawing.take() {
                        stroke.extend(points);
                        self.ink.push(stroke);
                    }
                }
                PointerPhase::Cancel => self.drawing = None,
            },
            Msg::ChangeAccent => {
                self.settings.blue = !self.settings.blue;
                if let Some(file) = &self.accent_file {
                    let _ = erosion_ui::runtime::persist(file, &self.settings.blue);
                }
            }
            Msg::OpenPlugins => self.nav.push(Page::Plugins(plugin_controls::Model::default())),
            Msg::Plugins(input) => if let Page::Plugins(model)=self.nav.current_mut() {model.update(input)},
            Msg::OpenMonitor => self.nav.push(Page::Monitor(monitor::Dashboard::default())),
            #[cfg(feature = "charts")]
            Msg::OpenStaticCharts => self.nav.push(Page::StaticCharts),
            Msg::ToggleFeed => {
                if let Page::Monitor(model) = self.nav.current_mut() { model.toggle(); }
            }
            #[cfg(feature = "charts")]
            Msg::Chart(action) => {
                if let Page::Monitor(model) = self.nav.current_mut() { model.history.select(action); }
            }
            Msg::QuoteBatch(run, quotes) => {
                if let Page::Monitor(model) = self.nav.current_mut() { model.receive(run, quotes); }
            }
            Msg::OpenProjects => self.nav.push(Page::Projects(projects::Page::list())),
            Msg::Projects(msg) => {
                if let Page::Projects(page) = self.nav.current_mut() {
                    match projects::update(page, &mut self.projects, msg) {
                        projects::Navigation::Push(next) => self.nav.push(Page::Projects(next)),
                        projects::Navigation::Back => self.nav.pop(),
                        projects::Navigation::Stay => {}
                    }
                }
            }
            Msg::Open(exhibit) => {
                let transition = match exhibit {
                    Exhibit::Motion | Exhibit::Video => Transition::Fade,
                    _ => Transition::System,
                };
                self.nav.push_with_transition(Page::Gallery(exhibit), transition);
            }
            Msg::StartBattery => self.devices.start_battery(&mut self.commands),
            Msg::StopBattery => self.devices.stop_battery(&mut self.commands),
            Msg::Battery(event) => self.devices.battery_event(event),
            Msg::Device(action) => self
                .effects
                .push(self.devices.request(action, &mut self.request_id)),
            Msg::Clear => self.ink.clear(),
            Msg::PresentModal => self.nav.present(Page::Gallery(Exhibit::Modal)),
            Msg::Dismiss => self.nav.pop(),
            Msg::Count => self.count += 1,
            Msg::Pulse | Msg::Shake => {
                self.feedback_event += 1;
                self.shake = matches!(msg, Msg::Shake);
            }
            Msg::Animate => self.moved = !self.moved,
            Msg::Insert => {
                self.rows.insert(0, self.next);
                self.next += 1;
            }
            Msg::Remove => {
                if let Some(id) = self.selected.take().or_else(|| self.rows.first().copied()) {
                    self.rows.retain(|item| *item != id);
                }
            }
            Msg::Reorder => {
                if let Some(id) = self.selected.or_else(|| self.rows.last().copied()) {
                    self.rows.retain(|item| *item != id);
                    self.rows.insert(0, id);
                }
            }
        }
        self.feed.reconcile(self.nav.current_mut());
    }
    fn view(&self) -> ViewScreen<Msg> {
        let page = self.nav.current();
        let filter_query = self.filter.to_lowercase();
        let mut theme = erosion_ui::design::Theme::STRATA;
        if self.settings.blue {
            theme.light.accent = "#41665C";
            theme.dark.accent = "#A8C6B7";
        }
        let exhibit = match page {
            Page::Plugins(model) => return model.view().theme(theme).map_msg(Msg::Plugins),
            Page::Monitor(model) => return model.view().theme(theme),
            #[cfg(feature = "charts")]
            Page::StaticCharts => return static_charts::view().theme(theme),
            Page::Gallery(exhibit) => exhibit,
            Page::Projects(page) => return projects::view(page, &self.projects).theme(theme).map_msg(Msg::Projects),
        };
        let title = match exhibit {
            Exhibit::Index => "Controls Gallery",
            Exhibit::Device => "Device utilities",
            Exhibit::Video => "Video surface",
            Exhibit::Ink => "Drawing surface",
            Exhibit::Inputs => "Inputs",
            Exhibit::Layout => "Layout",
            Exhibit::List => "Collections",
            Exhibit::Motion => "Motion",
            Exhibit::Modal => "Modal",
        };
        view! { d::screen(title).theme(theme) {
            match exhibit {
                Exhibit::Index => { catalog::view(&self.search); }
                Exhibit::Device => { self.devices.view(); }
                Exhibit::Layout => { for node in layout::view(self.width) { node; } }
                Exhibit::Video => {
                    text("heading", "A native player", Role::Title);
                    (Control::Video { source: "orbit_lines".into(), generation: 0 }).key("clip").height(240);
                    text("example", "Control::Video { source, generation }.key(\"clip\")", Role::Secondary);
                }
                Exhibit::Ink => {
                    text("heading", "Draw a line", Role::Title);
                    d::canvas("ink", 360, 200).label("Drawing area")
                        .shapes(self.ink.iter().chain(self.drawing.iter()).map(|points| Draw::Stroke {
                            points: points.clone(), color: "#9A69D5".into(), width: 5.,
                        }).collect()).on_pointer(Msg::Draw).height(220).surface().rounded(16);
                    d::button("clear", "Clear drawing").on_press(Msg::Clear);
                    text("example", "canvas(key, width, height).on_pointer(Msg::Draw)", Role::Secondary);
                }
                Exhibit::Inputs => {
                    text("heading", "Edit a live form", Role::Title);
                    d::field("name", "Display name", &self.settings.draft).on_input(Msg::Name);
                    d::toggle("switch", "Notifications", self.settings.checked).on_toggle(Msg::Toggle);
                    d::date("date", "Reminder date", &self.settings.date).on_input(Msg::Date);
                    d::slider("slider", "Intensity", self.settings.slider).on_slide(Msg::Slide);
                    ui!("progress" => Progress { label: "Intensity".into(), value: self.settings.slider });
                    text("result", format!("{}% intensity", self.settings.slider), Role::Secondary);
                    d::button("count", "Update another label").on_press(Msg::Count);
                    text("counter", format!("Updates: {}", self.count), Role::Body);
                    text("example", "slider(key, label, value).on_slide(Msg::Slide)", Role::Secondary);
                }
                Exhibit::List => {
                    d::field("filter", "Filter rows", &self.filter).on_input(Msg::Filter);
                    d::row("actions") {
                        d::button("insert", "Insert").on_press(Msg::Insert);
                        d::button("remove", "Delete").on_press(Msg::Remove);
                        d::button("reorder", "Move first").on_press(Msg::Reorder);
                    }
                    text("selected", self.selected.map_or_else(|| "Select a row to move or delete it".into(),
                        |id| format!("Selected row {id:04}")), Role::Secondary);
                    d::choice_list("rows", self.rows.iter().filter_map(|&id| {
                        let label = format!("Row {id:04}");
                        label.to_lowercase().contains(&filter_query).then_some(Item { id, label })
                    }).collect()).on_pick(Msg::Pick).flexible();
                }
                Exhibit::Motion => {
                    text("heading", "Interruptible motion", Role::Title);
                    d::button("animate", "Move card and reorder").on_press(Msg::Animate);
                    d::button("pulse", "Pulse card").on_press(Msg::Pulse);
                    d::button("shake", "Shake card").on_press(Msg::Shake);
                    d::column("reflow").animate_layout(Motion::default()) {
                        if !self.moved { text("first", "First", Role::Secondary); }
                        d::field("motion-draft", "Type while reordering", &self.motion_draft).on_input(Msg::MotionDraft);
                        if self.moved {
                            text("first", "First", Role::Secondary);
                            text("notice", "The order has changed", Role::Accent).presence(erosion_ui::design::Presence {
                                enter: Some(erosion_ui::design::PresenceEffect::FadeSlide),
                                exit: Some(erosion_ui::design::PresenceEffect::Fade),
                            });
                        }
                    }
                    d::button("modal", "Present modal").on_press(Msg::PresentModal);
                    column("motion-stage", vec![text("card", "A platform-animated surface", Role::Accent).styled(Style {
                        padding: 20,
                        radius: 16,
                        surface: true,
                        opacity: Some(if self.moved { 0.75 } else { 1.0 }),
                        scale: Some(if self.moved { 0.9 } else { 1.0 }),
                        rotation: Some(if self.moved { 4.0 } else { 0.0 }),
                        translation_x: Some(if self.moved { 12 } else { 0 }),
                        translation_y: Some(if self.moved { 18 } else { 0 }),
                        motion: Some(Motion {
                            duration_ms: 360,
                            easing: Easing::EaseInOut,
                        }),
                        ..Style::default()
                    }).feedback(
                        self.feedback_event,
                        if self.shake { MotionFeedback::Shake } else { MotionFeedback::Pulse },
                    )]).height(104);
                }
                Exhibit::Modal => {
                    text("heading", "Preview sheet", Role::Title);
                    text("hint", "Swipe down or use Dismiss.", Role::Secondary);
                    d::button("back", "Dismiss").on_press(Msg::Dismiss);
                }
            }
        }}
    }
}

#[cfg(test)]
mod tests;

pub fn open(
    directory: std::path::PathBuf,
    snapshot: Option<Value>,
) -> Result<Box<dyn erosion_ui::runtime::Application>, String> {
    Ok(Box::new(erosion_ui::app::AppAdapter::new(Gallery::open(
        directory, snapshot,
    ))))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
erosion_native_host::export_app!("gallery", open);
