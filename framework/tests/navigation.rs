use erosion_ui::{
    capabilities::{Operation, Outcome},
    runtime::{Application, Effect, Engine, Navigation, Request, Routes},
    widgets::strata_screen,
    HostEvent, Screen,
};
use serde_json::{json, Value};

#[derive(Default, Copy, Clone)]
enum Page {
    #[default]
    Home,
    Detail,
}

#[derive(Default)]
struct App {
    nav: Routes<Page>,
    effects: Vec<Effect>,
    results: Vec<u64>,
}

impl Application for App {
    fn navigation(&self) -> Navigation {
        self.nav.navigation()
    }
    fn update(&mut self, event: HostEvent) {
        match event {
            HostEvent::Press { key } if key == "open" => self.nav.present(Page::Detail),
            HostEvent::Back => self.nav.pop(),
            HostEvent::Press { key } if key == "record" => {
                self.effects.push(Effect::Capability {
                    id: 3,
                    request: Operation::Record,
                });
            }
            HostEvent::Press { key } if key == "cancel" => {
                self.effects.push(Effect::CancelCapability { id: 1 });
            }
            HostEvent::Press { key } => self.effects.push(Effect::Capability {
                id: key.parse().unwrap(),
                request: Operation::ClipboardRead,
            }),
            HostEvent::CapabilityResult { id, .. } => self.results.push(id),
            _ => {}
        }
    }
    fn effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }
    fn screen(&self) -> Screen {
        let title = match self.nav.current_page() {
            Page::Home => "Home".into(),
            Page::Detail => format!("Results: {:?}", self.results),
        };
        strata_screen(&title, vec![])
    }
    fn snapshot(&self) -> Value {
        json!(self.results)
    }
}

fn send(engine: &mut Engine, req: Request) -> Value {
    engine
        .reply(req, |_, _, _| Ok(Box::new(App::default())))
        .unwrap()
}

fn open() -> Engine {
    let mut engine = Engine::default();
    send(
        &mut engine,
        Request::Open {
            app: "test".into(),
            directory: ".".into(),
            snapshot: None,
            incremental: true,
        },
    );
    engine
}

fn dispatch(engine: &mut Engine, route: u64, event: HostEvent) -> Value {
    send(
        engine,
        Request::Dispatch {
            route,
            event,
            base: Some(0),
        },
    )
}

fn press(engine: &mut Engine, route: u64, key: &str) -> Value {
    dispatch(engine, route, HostEvent::Press { key: key.into() })
}

fn complete(engine: &mut Engine, route: u64, id: u64) {
    dispatch(
        engine,
        route,
        HostEvent::CapabilityResult {
            id,
            outcome: Outcome::Completed,
        },
    );
}

#[test]
fn requests_survive_navigation_and_old_controls_cannot_act_on_a_reopened_page() {
    let mut engine = open();
    let visit = press(&mut engine, 0, "open")["route"].as_u64().unwrap();
    let first = press(&mut engine, visit, "1")["effects"][0]["id"]
        .as_u64()
        .unwrap();
    let second = press(&mut engine, visit, "2")["effects"][0]["id"]
        .as_u64()
        .unwrap();
    assert_eq!(dispatch(&mut engine, visit, HostEvent::Back)["route"], 0);
    complete(&mut engine, visit, second);
    let reopened = press(&mut engine, 0, "open");
    assert_eq!(reopened["title"], "Results: [2]");
    let next = reopened["route"].as_u64().unwrap();
    assert_ne!(next, visit);
    assert_eq!(dispatch(&mut engine, visit, HostEvent::Back)["route"], next);
    assert!(press(&mut engine, visit, "9").get("effects").is_none());
    complete(&mut engine, visit, first);
    complete(&mut engine, visit, second);
    assert_eq!(send(&mut engine, Request::Snapshot), json!([2, 1]));
}

#[test]
fn superseded_canceled_and_foreign_requests_cannot_complete() {
    let mut engine = open();
    let old = press(&mut engine, 0, "1")["effects"][0]["id"]
        .as_u64()
        .unwrap();
    let replacement = press(&mut engine, 0, "1");
    assert_eq!(
        replacement["effects"][0],
        json!({"kind":"cancel_capability","id":old})
    );
    let new = replacement["effects"][1]["id"].as_u64().unwrap();
    complete(&mut engine, 0, old);
    press(&mut engine, 0, "cancel");
    complete(&mut engine, 0, new);
    let mut other = open();
    let foreign = press(&mut other, 0, "1")["effects"][0]["id"]
        .as_u64()
        .unwrap();
    press(&mut engine, 0, "1");
    complete(&mut engine, 0, foreign);
    assert_eq!(send(&mut engine, Request::Snapshot), json!([]));
    complete(&mut other, 0, foreign);
    assert_eq!(send(&mut other, Request::Snapshot), json!([1]));
}

#[test]
fn a_stream_accepts_progress_until_its_terminal_result() {
    let mut engine = open();
    let id = press(&mut engine, 0, "record")["effects"][0]["id"]
        .as_u64()
        .unwrap();
    let page = press(&mut engine, 0, "open")["route"].as_u64().unwrap();
    dispatch(
        &mut engine,
        0,
        HostEvent::CapabilityResult {
            id,
            outcome: Outcome::Recording,
        },
    );
    complete(&mut engine, 0, id);
    complete(&mut engine, page, id);
    assert_eq!(send(&mut engine, Request::Snapshot), json!([3, 3]));
}

#[test]
fn a_covered_page_keeps_its_state_and_a_popped_page_releases_it() {
    use std::rc::Rc;
    let draft = Rc::new(String::from("first draft"));
    let owner = Rc::downgrade(&draft);
    let mut routes = Routes::new(None);
    routes.push(Some(draft));
    routes.present(None);
    assert!(owner.upgrade().is_some());
    routes.pop();
    let text = routes.current_mut().as_mut().unwrap();
    assert_eq!(text.as_str(), "first draft");
    routes.pop();
    assert!(owner.upgrade().is_none());
    routes.pop();
    assert!(routes.current().is_none());
}
