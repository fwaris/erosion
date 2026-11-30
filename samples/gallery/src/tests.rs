use super::*;
use erosion_ui::{app::AppAdapter, runtime::Application};

struct Harness(AppAdapter<Gallery>);
impl Harness {
    fn new(gallery: Gallery) -> Self {
        Self(AppAdapter::new(gallery))
    }
    fn update(&mut self, event: HostEvent) {
        self.0.screen();
        self.0.update(event);
    }
    fn snapshot(&self) -> Value {
        self.0.snapshot()
    }
    fn screen(&self) -> erosion_ui::Screen {
        self.0.screen()
    }
}
use serde_json::json;

#[test]
fn cold_launch_restores_the_last_accent() {
    let directory = tempfile::tempdir().unwrap();
    let open = || Harness::new(Gallery::open(directory.path().to_owned(), None));
    let mut gallery = open();
    let original = gallery.snapshot()["blue"].clone();
    press(&mut gallery, "accent");
    let changed = gallery.snapshot()["blue"].clone();
    assert_ne!(changed, original);
    drop(gallery);
    assert_eq!(open().snapshot()["blue"], changed);
}

#[test]
fn width_breakpoint_rearranges_the_open_layout_page() {
    let mut gallery = Harness::new(Gallery::new(None));
    gallery.update(HostEvent::Press {
        key: "layout".into(),
    });
    for width in [599, 600, 820, 350] {
        gallery.update(HostEvent::WindowResized { width });
        let screen = gallery.screen();
        assert!(matches!(gallery.0.inner().nav.current(), Page::Gallery(Exhibit::Layout)));
        let Control::Column { children } = screen.root.control() else {
            panic!("missing page root")
        };
        let scroll = children.iter().find(|node| node.key() == "scroll").unwrap();
        let Control::Scroll { children } = scroll.control() else {
            panic!("missing scroll area")
        };
        let actions = children
            .iter()
            .find(|node| node.key() == "adaptive")
            .unwrap();
        assert_eq!(
            matches!(actions.control(), Control::Row { .. }),
            width >= 600
        );
        assert_eq!(
            matches!(actions.control(), Control::Column { .. }),
            width < 600
        );
    }
}

fn press(app: &mut Harness, key: &str) {
    app.update(HostEvent::Press { key: key.into() });
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|child| find(child, key))
}

fn root(app: &Harness) -> Value {
    json!(app.screen())["root"].take()
}

#[test]
fn catalogue_and_accent_survive_navigation() {
    let mut app = Harness::new(Gallery::new(None));
    press(&mut app, "accent");
    let home = root(&app);
    let accent = &home["style"]["theme"]["light"]["accent"];
    for key in [
        "inputs", "list", "layout", "motion", "video", "ink", "device", "projects",
    ] {
        assert!(find(&home, key).is_some());
        press(&mut app, key);
        let screen = root(&app);
        assert!(find(&screen, "accent").is_none());
        assert_eq!(&screen["style"]["theme"]["light"]["accent"], accent);
        app.update(HostEvent::Back);
    }
    for (query, key) in [
        ("SLIDER", "inputs"),
        ("canvas", "ink"),
        ("clipboard", "device"),
        #[cfg(feature = "charts")]
        ("rainfall", "static-charts"),
    ] {
        app.update(HostEvent::Input {
            key: "search".into(),
            value: query.into(),
        });
        let filtered = root(&app);
        assert_eq!(
            find(&filtered, "catalog").unwrap()["children"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(find(&filtered, key).is_some());
        press(&mut app, key);
        app.update(HostEvent::Back);
        assert_eq!(root(&app), filtered);
    }
    assert_eq!(
        root(&Harness::new(Gallery::new(Some(app.snapshot()))))["style"]["theme"]["light"]
            ["accent"],
        *accent
    );
}

#[test]
fn device_replies_belong_to_the_action_section_and_visit() {
    let mut app = Harness::new(Gallery::new(None));
    press(&mut app, "device");
    press(&mut app, "copy");
    let copy = app.0.inner().request_id;
    press(&mut app, "paste");
    let paste = app.0.inner().request_id;
    press(&mut app, "unlock");
    let verify = app.0.inner().request_id;
    app.update(HostEvent::CapabilityResult {
        id: verify,
        outcome: Outcome::Canceled,
    });
    app.update(HostEvent::CapabilityResult {
        id: paste,
        outcome: Outcome::Text {
            value: "example".into(),
        },
    });
    app.update(HostEvent::CapabilityResult {
        id: copy,
        outcome: Outcome::Completed,
    });
    let screen = root(&app);
    assert_eq!(
        find(&screen, "clipboard-result").unwrap()["label"],
        "Clipboard text: example"
    );
    assert_eq!(
        find(&screen, "authentication-result").unwrap()["label"],
        "Request canceled."
    );
    press(&mut app, "read");
    let old = app.0.inner().request_id;
    app.update(HostEvent::Back);
    press(&mut app, "device");
    press(&mut app, "read");
    let current = app.0.inner().request_id;
    app.update(HostEvent::CapabilityResult {
        id: old,
        outcome: Outcome::Text {
            value: "stale".into(),
        },
    });
    assert_eq!(
        find(&root(&app), "storage-result").unwrap()["label"],
        "Waiting for device…"
    );
    app.update(HostEvent::CapabilityResult {
        id: current,
        outcome: Outcome::Unavailable,
    });
    assert_eq!(
        find(&root(&app), "storage-result").unwrap()["label"],
        "No stored value returned."
    );
}

#[test]
fn form_events_resolve_only_on_the_mounted_exhibit() {
    let mut app = Harness::new(Gallery::new(None));
    press(&mut app, "inputs");
    app.update(HostEvent::Toggle {
        key: "switch".into(),
        checked: true,
    });
    app.update(HostEvent::Slide {
        key: "slider".into(),
        value: 73,
    });
    app.update(HostEvent::Input {
        key: "date".into(),
        value: "2026-05-18".into(),
    });
    app.update(HostEvent::Back);
    app.update(HostEvent::Slide {
        key: "slider".into(),
        value: 9,
    });
    assert_eq!(app.snapshot()["slider"], 73);
    assert_eq!(app.snapshot()["checked"], true);
    assert_eq!(app.snapshot()["date"], "2026-05-18");
    press(&mut app, "list");
    app.update(HostEvent::Pick {
        key: "rows".into(),
        id: 42,
    });
    assert_eq!(
        find(&root(&app), "selected").unwrap()["label"],
        "Selected row 0042"
    );
}

#[test]
fn projects_filter_draft_and_saved_record_have_separate_lifetimes() {
    let mut app = Harness::new(Gallery::new(None));
    let input = |key: &str, value: &str| HostEvent::Input { key: key.into(), value: value.into() };
    press(&mut app, "projects");
    app.update(input("project-filter", "garden"));
    let filtered = root(&app);
    assert!(find(&filtered, "project-1").is_none());
    press(&mut app, "project-0");
    let original = root(&app);
    press(&mut app, "edit-task");
    app.update(input("task-draft", "Unsaved"));
    app.update(HostEvent::Back);
    assert_eq!(root(&app), original);
    press(&mut app, "edit-task");
    assert_eq!(find(&root(&app), "task-draft").unwrap()["value"], "Plant the seedlings");
    app.update(input("task-draft", "Water the garden"));
    press(&mut app, "save-task");
    assert_eq!(find(&root(&app), "task").unwrap()["label"], "Water the garden");
    app.update(HostEvent::Back);
    assert_eq!(root(&app), filtered);
    app.update(HostEvent::Back);
    press(&mut app, "projects");
    assert!(find(&root(&app), "project-1").is_some());
    press(&mut app, "project-0");
    assert_eq!(find(&root(&app), "task").unwrap()["label"], "Water the garden");
}

#[test]
fn events_from_a_discarded_editor_cannot_edit_or_save_its_replacement() {
    use erosion_ui::runtime::{Engine, Request};
    let mut engine = Engine::default();
    let mut send = |request| {
        engine.reply(request, |_, _, _| Ok(Box::new(AppAdapter::new(Gallery::new(None))))).unwrap()
    };
    let home = send(Request::Open {
        app: "gallery".into(), directory: ".".into(), snapshot: None, incremental: false,
    });
    let mut dispatch = |reply: &Value, event| send(Request::Dispatch {
        route: reply["route"].as_u64().unwrap(), event, base: None,
    });
    let tap = |key: &str| HostEvent::Press { key: key.into() };
    let list = dispatch(&home, tap("projects"));
    let detail = dispatch(&list, tap("project-0"));
    let first = dispatch(&detail, tap("edit-task"));
    let detail = dispatch(&first, HostEvent::Back);
    let next = dispatch(&detail, tap("edit-task"));
    assert_ne!(first["route"], next["route"]);
    dispatch(&first, HostEvent::Input { key: "task-draft".into(), value: "stale".into() });
    let after = dispatch(&first, tap("save-task"));
    assert_eq!(after["route"], next["route"]);
    let detail = dispatch(&next, tap("save-task"));
    assert_eq!(find(&detail["root"], "task").unwrap()["label"], "Plant the seedlings");
}
