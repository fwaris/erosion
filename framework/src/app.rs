//! Adapters for applications whose views bind controls to typed messages.
use crate::{
    declarative::{MountedView, ViewScreen},
    runtime::{Application, Effect, Navigation},
    HostEvent, Screen,
};
pub use crate::channel::{AppSender, TrySendError};
use crate::channel::Inbox;
use serde_json::Value;
use std::sync::Arc;

/// Implement this when an app needs native callbacks or runtime hooks.
pub trait ErosionApp: Send {
    type Msg: Clone + Send;
    fn update(&mut self, msg: Self::Msg);
    fn view(&self) -> ViewScreen<Self::Msg>;
    fn commands(&mut self) -> Option<&mut crate::commands::Commands<Self::Msg>> { None }
    /// Called after the native host opens the app, with a sender unique to this attachment.
    fn on_attach(&mut self, _sender: AppSender<Self::Msg>) {}
    /// The old sender is closed before this hook runs. Release attachment-owned work here.
    fn on_detach(&mut self) {}
    fn on_host_event(&mut self, _event: HostEvent) {}
    fn snapshot(&self) -> Value {
        Value::Null
    }
    fn navigation(&self) -> Navigation {
        Navigation::default()
    }
    fn effects(&mut self) -> Vec<Effect> {
        Vec::new()
    }
    fn keep_screen_awake(&self) -> bool { false }
    fn uses_clock(&self) -> bool {
        false
    }
}

#[deprecated(note = "Use ErosionApp instead")]
pub use ErosionApp as DeclarativeApp;

/// Adapts an app's typed messages and views to the engine's [`Application`] interface.
pub struct AppAdapter<A: ErosionApp> {
    app: A,
    mounted: MountedView<A::Msg>,
    inbox: Option<Inbox<A::Msg>>,
}

impl<A: ErosionApp> AppAdapter<A> {
    pub fn new(app: A) -> Self {
        Self {
            app,
            inbox: None,
            mounted: MountedView::default(),
        }
    }
    pub fn inner(&self) -> &A {
        &self.app
    }
    pub fn into_inner(mut self) -> A {
        self.detach();
        self.app
    }
}

impl<A: ErosionApp> Application for AppAdapter<A> {
    fn attach(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.detach();
        let (inbox, sender) = Inbox::new(wake);
        self.inbox = Some(inbox);
        self.app.on_attach(sender);
    }
    fn detach(&mut self) {
        if self.inbox.take().is_some() {
            if let Some(commands) = self.app.commands() { *commands = Default::default(); }
            self.app.on_detach();
        }
    }
    fn deliver_message(&mut self) -> Option<bool> {
        let (msg, more) = self.inbox.as_ref()?.pop()?;
        self.app.update(msg);
        Some(more)
    }
    fn update(&mut self, event: HostEvent) {
        if let HostEvent::CommandResult { id, outcome } = event {
            if let Some(msg) = self.app.commands().and_then(|commands| commands.receive(id, outcome)) {
                self.app.update(msg);
            }
            return;
        }
        match self.mounted.dispatch(event) {
            Ok(msg) => self.app.update(msg),
            Err(HostEvent::ControlEvent { .. }) => (),
            Err(event) => self.app.on_host_event(event),
        }
    }
    fn screen(&self) -> Screen {
        self.mounted.render(self.app.view())
    }
    fn snapshot(&self) -> Value {
        self.app.snapshot()
    }
    fn navigation(&self) -> Navigation {
        self.app.navigation()
    }
    fn effects(&mut self) -> Vec<Effect> {
        let mut effects = self.app.effects();
        if let Some(commands) = self.app.commands() { effects.extend(commands.effects()); }
        effects
    }
    fn keep_screen_awake(&self) -> bool { self.app.keep_screen_awake() }
    fn uses_clock(&self) -> bool {
        self.app.uses_clock()
    }
}

struct SingleScreen<M, Msg> {
    model: M,
    update: fn(&M, Msg) -> M,
    view: fn(&M) -> ViewScreen<Msg>,
}

impl<M: Send, Msg: Clone + Send> ErosionApp for SingleScreen<M, Msg> {
    type Msg = Msg;
    fn update(&mut self, msg: Msg) {
        self.model = (self.update)(&self.model, msg);
    }
    fn view(&self) -> ViewScreen<Msg> {
        (self.view)(&self.model)
    }
}

pub fn single_screen<M: Send, Msg: Clone + Send>(
    model: M,
    update: fn(&M, Msg) -> M,
    view: fn(&M) -> ViewScreen<Msg>,
) -> impl Application {
    AppAdapter::new(SingleScreen {
        model,
        update,
        view,
    })
}

/// Register a single-screen app using its initial model, update function and view.
#[macro_export]
macro_rules! erosion_app {
    ($init:expr, $update:expr, $view:expr $(,)?) => {
        const _: fn() -> Box<dyn $crate::runtime::Application> = {
            fn open_app() -> Box<dyn $crate::runtime::Application> {
                Box::new($crate::app::single_screen(($init)(), $update, $view))
            }
            #[cfg(any(target_os = "android", target_os = "ios"))]
            ::erosion_native_host::export_app!(concat!("app-", env!("CARGO_PKG_NAME")), |_, _| Ok(
                open_app()
            ));
            open_app
        };
    };
}
