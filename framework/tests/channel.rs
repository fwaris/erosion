use erosion_ui::{
    app::{AppAdapter, AppSender, ErosionApp},
    declarative::{screen, ViewScreen},
    runtime::{Application, Effect, Engine, Navigation, Request, Routes},
};
use serde_json::Value;
use std::{path::PathBuf, sync::mpsc};

#[derive(Default)]
struct Pages {
    nav: Routes<String>,
    effects: Vec<Effect>,
}

impl ErosionApp for Pages {
    type Msg = String;
    fn on_attach(&mut self, sender: AppSender<String>) {
        sender.try_send("Opened by worker".into()).unwrap();
    }
    fn update(&mut self, page: String) {
        self.nav.push(page);
        self.effects.push(Effect::Tilt { enabled: true });
    }
    fn view(&self) -> ViewScreen<String> {
        screen(self.nav.current())
    }
    fn effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }
    fn navigation(&self) -> Navigation {
        self.nav.navigation()
    }
}

fn factory(_: &str, _: PathBuf, _: Option<Value>) -> Result<Box<dyn Application>, String> {
    Ok(Box::new(AppAdapter::new(Pages::default())))
}

#[test]
fn queued_wake_after_host_replacement_cannot_deliver_to_the_new_attachment() {
    let mut engine = Engine::default();
    engine
        .reply(
            Request::Open {
                app: "test".into(),
                directory: ".".into(),
                snapshot: None,
                incremental: true,
            },
            factory,
        )
        .unwrap();
    let (wake, events) = mpsc::channel();
    let wake_again = wake.clone();
    let old = engine.attach(move |id| wake.send(id).unwrap()).unwrap();
    let current = engine
        .attach(move |id| wake_again.send(id).unwrap())
        .unwrap();
    assert_eq!(events.try_iter().collect::<Vec<_>>(), [old, current]);
    engine.detach(old);
    let drain = |engine: &mut Engine, attachment| {
        engine
            .reply(
                Request::Drain {
                    attachment,
                    base: 1,
                },
                factory,
            )
            .unwrap()
    };
    assert_eq!(drain(&mut engine, old)["idle"], true);
    let reply = drain(&mut engine, current);
    assert_eq!(reply["route"], 1);
    assert_eq!(reply["title"], "Opened by worker");
    assert_eq!(reply["effects"][0]["kind"], "tilt");
    assert_eq!(drain(&mut engine, current)["idle"], true);
    engine.detach(current);
}
