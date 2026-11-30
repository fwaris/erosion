use erosion_ui::{
    app::{AppAdapter, AppSender, ErosionApp},
    commands::{Commands, StreamEvent, WatchLocation},
    declarative::{screen, ViewScreen},
    runtime::{Engine, Navigation, Request, Routes},
    HostEvent,
};
use serde_json::{json, Value};

#[derive(Default)]
struct App {
    commands: Commands<String>,
    pages: Routes<String>,
}
impl ErosionApp for App {
    type Msg = String;
    fn commands(&mut self) -> Option<&mut Commands<String>> {
        Some(&mut self.commands)
    }
    fn on_attach(&mut self, _: AppSender<String>) {
        self.commands.subscribe(WatchLocation, |event| match event {
            StreamEvent::Next(fix) => format!("fix {}", fix.timestamp_ms),
            other => format!("{other:?}"),
        });
    }
    fn on_host_event(&mut self, event: HostEvent) {
        match event {
            HostEvent::Back => self.pages.push("another page".into()),

            _ => {}
        }
    }
    fn update(&mut self, msg: String) {
        self.pages.push(msg);
    }

    fn view(&self) -> ViewScreen<String> {
        screen(self.pages.current())
    }
    fn navigation(&self) -> Navigation {
        self.pages.navigation()
    }
}

#[test]
fn observer_survives_navigation_and_rejects_old_attachment_callbacks() {
    fn send(engine: &mut Engine, req: Request) -> Value {
        engine
            .reply(req, |_, _, _| Ok(Box::new(AppAdapter::new(App::default()))))
            .unwrap()
    }
    fn event(engine: &mut Engine, event: Value) -> Value {
        send(
            engine,
            serde_json::from_value(json!({"op":"dispatch","route":0,"event":event})).unwrap(),
        )
    }
    fn fix(id: u64) -> Value {
        json!({"kind":"capability_result","id":id,"outcome":{"status":"stream","event":{"kind":"next","value":{
            "point":{"latitude":1.0,"longitude":2.0},"timestamp_ms":17,"accuracy_m":3.0,"reduced":false
        }}}})
    }
    let mut engine = Engine::default();
    send(
        &mut engine,
        Request::Open {
            app: "test".into(),
            directory: ".".into(),
            snapshot: None,
            incremental: false,
        },
    );
    let old = engine.attach(|_| {}).unwrap();
    let first = send(&mut engine, Request::Sync)["effects"][0]["id"]
        .as_u64()
        .unwrap();
    assert_eq!(
        event(&mut engine, json!({"kind":"back"}))["title"],
        "another page"
    );
    assert_eq!(event(&mut engine, fix(first))["title"], "fix 17");
    engine.detach(old);
    engine.attach(|_| {}).unwrap();
    let next = send(&mut engine, Request::Sync)["effects"][0]["id"]
        .as_u64()
        .unwrap();
    assert_ne!(first, next);
    let stale = event(&mut engine, fix(first));
    let accepted = event(&mut engine, fix(next));
    assert_ne!(stale["route"], accepted["route"]);
}
