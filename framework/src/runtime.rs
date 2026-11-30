//! Shared app lifecycle and revisioned transport.
use crate::capabilities::{Operation, Outcome};
use crate::{changes, HostEvent, Screen};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

// Native callbacks can outlive the Engine that issued the request.
static NEXT_CAPABILITY: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_capability() -> u64 { NEXT_CAPABILITY.fetch_add(1, Ordering::Relaxed) }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Delivery { Once, Streaming, AttachmentPlugin, TypedOnce, TypedStream }

#[derive(Default)]
struct PendingCapabilities(HashMap<u64, (u64, Delivery)>);

impl PendingCapabilities {
    fn detach_plugins(&mut self) {
        self.0.retain(|_, (_, kind)| !matches!(kind, Delivery::AttachmentPlugin | Delivery::TypedOnce | Delivery::TypedStream));
    }

    fn retire(&mut self, local: u64) -> Option<u64> {
        let wire = self
            .0
            .iter()
            .find(|(_, (id, kind))| *id == local && !matches!(kind, Delivery::TypedOnce | Delivery::TypedStream))
            .map(|(&wire, _)| wire)?;
        self.0.remove(&wire);
        Some(wire)
    }

    fn issue(&mut self, effects: Vec<Effect>) -> Vec<Effect> {
        let mut native = Vec::with_capacity(effects.len());
        for effect in effects {
            match effect {
                Effect::Capability { id, request } => {
                    if let Some(old) = self.retire(id) {
                        native.push(Effect::CancelCapability { id: old });
                    }
                    let wire = next_capability();
                    let delivery = match request {
                        Operation::Locate { watch: true } | Operation::PlayAudio { .. } | Operation::Record => Delivery::Streaming,
                        Operation::Plugin { .. } => Delivery::AttachmentPlugin,
                        _ => Delivery::Once,
                    };
                    self.0.insert(wire, (id, delivery));
                    native.push(Effect::Capability { id: wire, request });
                }
                Effect::CancelCapability { id } => {
                    if let Some(wire) = self.retire(id) {
                        native.push(Effect::CancelCapability { id: wire });
                    }
                }
                Effect::Perform { id, request } => {
                    self.0.insert(id, (id, Delivery::TypedOnce));
                    native.push(Effect::Capability { id, request });
                }
                Effect::Subscribe { id, .. } => {
                    self.0.insert(id, (id, Delivery::TypedStream));
                    native.push(effect);
                }
                Effect::CancelCommand { id } => {
                    if self.0.remove(&id).is_some() { native.push(Effect::CancelCapability { id }); }
                }
                other => native.push(other),
            }
        }
        native
    }

    fn receive(&mut self, wire: u64, outcome: Outcome) -> Option<HostEvent> {
        let &(id, delivery) = self.0.get(&wire)?;
        if matches!(delivery, Delivery::TypedOnce | Delivery::TypedStream) {
            if delivery == Delivery::TypedOnce { self.0.remove(&wire); }
            return Some(HostEvent::CommandResult { id, outcome });
        }
        if delivery != Delivery::Streaming
            || !matches!(
                outcome,
                Outcome::Location { .. } | Outcome::Recording | Outcome::Playback { .. }
            )
        {
            self.0.remove(&wire);
        }
        Some(HostEvent::CapabilityResult { id, outcome })
    }
}

pub trait Application: Send {
    #[doc(hidden)]
    fn attach(&mut self, _wake: std::sync::Arc<dyn Fn() + Send + Sync>) {}
    #[doc(hidden)]
    fn detach(&mut self) {}
    #[doc(hidden)]
    fn deliver_message(&mut self) -> Option<bool> { None }
    fn update(&mut self, event: HostEvent);
    fn screen(&self) -> Screen;
    fn snapshot(&self) -> Value;
    fn navigation(&self) -> Navigation {
        Navigation::default()
    }
    fn effects(&mut self) -> Vec<Effect> {
        Vec::new()
    }
    fn keep_screen_awake(&self) -> bool { false }
    /// Request monotonic clock events while the screen is busy.
    fn uses_clock(&self) -> bool {
        false
    }
}

#[derive(Default, PartialEq, serde::Serialize)]
pub struct Navigation {
    stack: Vec<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    handles_root_back: bool,
    modal: bool,
    transition: Transition,
}

impl Navigation {
    /// Deliver system Back to the app even when the root page is visible.
    pub fn handle_root_back(mut self) -> Self {
        if self.stack.is_empty() {
            self.stack.push(0);
        }
        self.handles_root_back = true;
        self
    }

    fn current(&self) -> u64 {
        self.stack.last().copied().unwrap_or_default()
    }
}

#[derive(Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    #[default]
    System,
    Fade,
    Immediate,
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Effect {
    #[serde(skip)]
    Perform { id: u64, request: Operation },
    Subscribe { id: u64, source: crate::commands::Source, policy: crate::commands::Policy },
    #[serde(skip)]
    CancelCommand { id: u64 },
    Capability {
        id: u64,
        request: crate::capabilities::Operation,
    },
    CancelCapability {
        id: u64,
    },
    ScheduleReminder {
        id: u32,
        title: String,
        url: String,
        delay_seconds: u32,
    },
    CancelReminder {
        id: u32,
    },
    StartSpeech {
        generation: u64,
    },
    FinishSpeech {
        generation: u64,
    },
    CancelSpeech,
    Rtc {
        generation: u64,
        command: serde_json::Value,
    },
    Tilt {
        enabled: bool,
    },
    Fullscreen {
        key: String,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Open {
        directory: PathBuf,
        snapshot: Option<Value>,
        #[serde(default)]
        app: String,
        #[serde(default)]
        incremental: bool,
    },
    Dispatch {
        route: u64,
        event: HostEvent,
        base: Option<u64>,
    },
    Snapshot,
    SnapshotEnvelope,
    Drain { attachment: u64, base: u64 },
    Sync,
}

pub type Factory = fn(&str, PathBuf, Option<Value>) -> Result<Box<dyn Application>, String>;

#[derive(Default)]
pub struct Engine {
    attachment: Option<u64>,
    app: Option<Box<dyn Application>>,
    previous: Option<Screen>,
    pending: PendingCapabilities,
    presentation: Navigation,
    revision: u64,
}

impl Engine {
    /// Attach a host after Open. The callback must enqueue work on its UI thread.
    pub fn attach(&mut self, wake: impl Fn(u64) + Send + Sync + 'static) -> Option<u64> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let app = self.app.as_mut()?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        app.attach(std::sync::Arc::new(move || wake(id)));
        if self.attachment.is_some() { self.pending.detach_plugins(); }
        self.attachment = Some(id);
        Some(id)
    }

    pub fn detach(&mut self, id: u64) {
        if self.attachment == Some(id) {
            self.pending.detach_plugins();
            self.attachment = None;
            if let Some(app) = self.app.as_mut() { app.detach(); }
        }
    }

    pub fn reply(&mut self, request: Request, factory: Factory) -> Result<Value, String> {
        let mut more_messages = false;
        let (incremental, base) = match request {
            Request::Open {
                directory,
                snapshot,
                app,
                incremental,
            } => {
                if self.app.is_none() {
                    self.app = Some(factory(&app, directory, snapshot)?);
                }
                (incremental, None)
            }
            Request::Dispatch { route, event, base } => {
                let app = self.app.as_mut().ok_or("Open the engine first")?;
                match event {
                    HostEvent::CapabilityResult { id, outcome } => {
                        if let Some(result) = self.pending.receive(id, outcome) {
                            app.update(result);
                        }
                    }
                    HostEvent::Poll => app.update(event),
                    _ if route == self.presentation.current() => app.update(event),
                    _ => {}
                }
                (base.is_some(), base)
            }
            Request::Drain { attachment, base } => {
                if self.attachment != Some(attachment) { return Ok(json!({"idle": true})); }
                let Some(more) = self.app.as_mut().and_then(|app| app.deliver_message()) else {
                    return Ok(json!({"idle": true}));
                };
                more_messages = more;
                (true, Some(base))
            }
            Request::SnapshotEnvelope => {
                let app = self.app.as_ref().ok_or("Open the engine first")?;
                return Ok(json!({ "snapshot": app.snapshot() }));
            }
            Request::Snapshot => {
                return Ok(self.app.as_ref().ok_or("Open the engine first")?.snapshot())
            }
            Request::Sync => (true, None),
        };
        let app = self.app.as_mut().ok_or("Open the engine first")?;
        let presentation = app.navigation();
        let next = app.screen();
        let route = presentation.current();
        let effects = self.pending.issue(app.effects());
        let old_revision = self.revision;
        if incremental {
            self.revision += 1;
        }
        let patch = self
            .previous
            .as_ref()
            .filter(|_| {
                incremental && base == Some(old_revision) && self.presentation == presentation
            })
            .and_then(|previous| changes::compare(previous, &next));
        let mut reply = if let Some(patch) = patch {
            json!({"base":old_revision,"revision":self.revision,"route":route,"busy":next.busy,"changes":patch})
        } else {
            let mut full = serde_json::to_value(&next).map_err(|e| e.to_string())?;
            full["route"] = json!(route);
            if incremental {
                full["revision"] = json!(self.revision);
            }
            if !presentation.stack.is_empty() {
                full["presentation"] = json!(presentation);
            }
            full
        };
        if more_messages { reply["more_messages"] = json!(true); }
        if !effects.is_empty() {
            reply["effects"] = json!(effects);
        }
        if app.keep_screen_awake() { reply["keep_screen_awake"] = json!(true); }
        if app.uses_clock() {
            reply["clock"] = json!(true);
        }
        self.presentation = presentation;
        self.previous = incremental.then_some(next);
        Ok(reply)
    }
}

/// Model-owned navigation. Each entry gets an opaque identity for native input delivery.
pub struct Routes<T> {
    pages: Vec<(u64, T)>,
    next: u64,
    modal: bool,
    transition: Transition,
}

impl<T: Default> Default for Routes<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> Routes<T> {
    pub fn new(root: T) -> Self {
        Self {
            pages: vec![(0, root)],
            next: 1,
            modal: false,
            transition: Transition::System,
        }
    }
    pub fn push(&mut self, page: T) {
        self.push_with_transition(page, Transition::System);
    }
    pub fn push_with_transition(&mut self, page: T, transition: Transition) {
        assert!(!self.modal, "dismiss the current modal before pushing");
        self.pages.push((self.next, page));
        self.next += 1;
        self.transition = transition;
    }
    pub fn present(&mut self, page: T) {
        self.push(page);
        self.modal = true;
    }
    pub fn pop(&mut self) {
        if self.pages.len() > 1 {
            self.pages.pop();
        }
        self.modal = false;
        self.transition = Transition::System;
    }
    /// Borrow the active page. Covered pages keep their state until popped.
    pub fn current(&self) -> &T {
        &self.pages.last().expect("root route").1
    }
    /// Update state owned by the current visit.
    pub fn current_mut(&mut self) -> &mut T {
        &mut self.pages.last_mut().expect("root route").1
    }
    /// Get the active page by value when the page type is copyable.
    pub fn current_page(&self) -> T
    where
        T: Copy,
    {
        *self.current()
    }
    /// Return this value from the application navigation hook.
    pub fn navigation(&self) -> Navigation {
        Navigation {
            stack: self.pages.iter().map(|(id, _)| *id).collect(),
            handles_root_back: false,
            modal: self.modal,
            transition: match self.transition {
                Transition::System => Transition::System,
                Transition::Fade => Transition::Fade,
                Transition::Immediate => Transition::Immediate,
            },
        }
    }
}

pub fn restore<T: serde::de::DeserializeOwned + Default>(path: &std::path::Path) -> T {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn persist<T: serde::Serialize>(path: &std::path::Path, value: &T) -> Result<(), String> {
    use std::io::Write;
    let folder = path.parent().ok_or("Missing storage directory")?;
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let data = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    let mut temporary = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
    temporary.write_all(&data).map_err(|e| e.to_string())?;
    temporary.as_file().sync_all().map_err(|e| e.to_string())?;
    temporary.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod plugin_tests {
    use super::*;

    fn start(pending: &mut PendingCapabilities) -> u64 {
        let effect = Effect::Capability {
            id: 7,
            request: Operation::Plugin {
                library: "test.fixture".into(),
                method: "choose".into(),
                payload: Value::Null,
            },
        };
        match pending.issue(vec![effect]).pop().unwrap() {
            Effect::Capability { id, .. } => id,
            _ => panic!("expected the new capability request"),
        }
    }

    #[test]
    fn plugin_results_are_one_shot_and_reuse_cancellation_and_detach_retire_old_ids() {
        let mut pending = PendingCapabilities::default();
        let old = start(&mut pending);
        let current = start(&mut pending);
        assert!(pending.receive(old, Outcome::Canceled).is_none());
        assert!(matches!(pending.receive(current, Outcome::Plugin { payload: Value::Null }),
            Some(HostEvent::CapabilityResult { id: 7, .. })));
        assert!(pending.receive(current, Outcome::Canceled).is_none());
        let canceled = start(&mut pending);
        let effects = pending.issue(vec![Effect::CancelCapability { id: 7 }]);
        assert!(matches!(&effects[..], [Effect::CancelCapability { id }] if *id == canceled));
        assert!(pending.receive(canceled, Outcome::Canceled).is_none());
        let detached = start(&mut pending);
        pending.detach_plugins();
        assert!(pending.receive(detached, Outcome::Canceled).is_none());
    }
}
