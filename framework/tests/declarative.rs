use erosion_ui::{
    declarative::*,
    design::Role,
    runtime::{Application, Engine, Request},
    view, HostEvent, Screen,
};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Choose(u8),
    Edited(String),
    Join,
}

#[test]
fn screen_theme_overrides_only_the_palette() {
    use erosion_ui::{design::Theme, widgets::theme};

    let custom = theme("#FFFFFF", "#004488", "#111111", "#88CCFF");
    let style = |view: ViewScreen<Msg>| view.into_parts().0.root.style().unwrap().clone();
    let default = style(screen("Default"));
    let themed = style(screen("Custom").theme(custom));
    assert!(default.theme == Some(Theme::STRATA));
    assert!(themed.theme == Some(custom));
    assert!(default.strata.is_some() && themed.strata == default.strata);
    assert_eq!(themed.padding, default.padding);
}

#[test]
fn control_payloads_render_while_action_bindings_stay_in_rust() {
    let view: ViewScreen<Msg> = view! { screen("Controls") {
        button("join", "Join").icon("arrow").accessibility_action("confirm", "Confirm", Msg::Join);
        canvas("aim", 160, 160).label("Aim")
            .on_pointer(|_, _| Msg::Choose(2))
            .accessibility_action("west", "Rotate left", Msg::Choose(1));
        icon_button("kick", "Kick", "throw").filled(true).on_press(Msg::Choose(3));
    } };
    let (screen, bindings) = view.into_parts();
    let wire = json!(screen);
    let nodes = &wire["root"]["children"];
    assert_eq!(nodes[0]["button_icon"], "arrow");
    assert_eq!(nodes[1]["ink"], true);
    assert_eq!(nodes[1]["accessibility_actions"], json!([["west", "Rotate left"]]));
    assert!(nodes[1].get("button_icon").is_none());
    assert_eq!(nodes[2]["filled"], true);
    for (key, expected) in [("west", Msg::Choose(1)), ("confirm", Msg::Join), ("kick", Msg::Choose(3))] {
        assert_eq!(bindings.resolve(HostEvent::Press { key: key.into() }).ok(), Some(expected));
    }
}

#[test]
fn adapter_routes_each_event_once_using_its_own_current_bindings() {
    use erosion_ui::app::{AppAdapter, ErosionApp};

    #[derive(Default)]
    struct Picker {
        selected: Vec<u8>,
        unbound: Vec<HostEvent>,
    }
    impl ErosionApp for Picker {
        type Msg = Msg;
        fn view(&self) -> ViewScreen<Msg> {
            options(&[1], Some(self.selected.is_empty()))
        }
        fn update(&mut self, msg: Msg) {
            let Msg::Choose(id) = msg else { panic!("unexpected message") };
            self.selected.push(id);
        }
        fn on_host_event(&mut self, event: HostEvent) {
            self.unbound.push(event);
        }
    }

    let press = || HostEvent::Press { key: "item-1".into() };
    let mut first = AppAdapter::new(Picker::default());
    let mut second = AppAdapter::new(Picker::default());
    first.screen();
    second.screen();
    first.update(press());
    first.screen();
    first.update(press());
    first.update(HostEvent::Back);
    second.update(press());
    let first = first.into_inner();
    let second = second.into_inner();
    assert_eq!(first.selected, [1]);
    assert!(matches!(first.unbound.as_slice(), [HostEvent::Press { key }, HostEvent::Back] if key == "item-1"));
    assert_eq!(second.selected, [1]);
    assert!(second.unbound.is_empty());
}

fn component(id: u8) -> Fragment<Msg> {
    view! { fragment() {
        let key = format!("item-{id}");
        button(&key, "Choose").on_press(Msg::Choose(id));
        text(&format!("label-{id}"), format!("Item {id}"), Role::Secondary);
    } }
}

fn options(items: &[u8], selection: Option<bool>) -> ViewScreen<Msg> {
    view! { screen("Options") {
        if let Some(value) = selection {
            match value {
                true => {
                    for id in items { component(*id); }
                }
                false => {}
            }
        }
        toolbar {
            if selection == Some(true) {
                toolbar_item("join","Join","plus").on_press(Msg::Join);
            }
        }
    } }
}

#[test]
fn motion_modifiers_encode_keyed_targets_and_optional_defaults() {
    use erosion_ui::{design::{Feedback, Motion, Easing, Presence, PresenceEffect}, widgets::ViewModifiers};
    let timing = Motion { duration_ms: 180, easing: Easing::EaseOut };
    let view: ViewScreen<Msg> = view! { screen("Motion") {
        column("items").animate_layout(timing) {
            button("plain", "Plain");
            button("card", "Move").scale(1.25).rotation(5.).translation_x(10).motion(timing)
                .presence(Presence { enter: Some(PresenceEffect::FadeSlide), exit: None })
                .feedback(u64::MAX, Feedback::Pulse);
        }
    } };
    let mounted = MountedView::default();
    let screen = json!(mounted.render(view));
    let group = &screen["root"]["children"][0];
    assert_eq!(group["style"]["layout_motion"]["duration_ms"], 180);
    let plain = &group["children"][0]["style"];
    for name in ["layout_motion", "scale", "feedback", "presence"] {
        assert!(plain.get(name).is_none());
    }
    let card = &group["children"][1];
    assert_eq!(card["key"], "card");
    assert_eq!(card["style"]["presence"]["enter"], "fade_slide");
    assert_eq!(card["style"]["feedback"], json!({"event_id": u64::MAX.to_string(), "effect": "pulse"}));
    assert_eq!(card["style"]["scale"], 1.25);
}

fn press(key: &str) -> HostEvent {
    HostEvent::Press { key: key.into() }
}

#[test]
fn components_emit_ordered_siblings_with_stable_bindings() {
    for ids in [[1, 2], [2, 1]] {
        let (screen, bindings) = options(&ids, Some(true)).into_parts();
        let serialized = json!(screen);
        let keys: Vec<_> = serialized["root"]["children"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["key"].as_str().unwrap())
            .collect();
        assert_eq!(
            keys,
            ids.into_iter()
                .flat_map(|id| [format!("item-{id}"), format!("label-{id}")])
                .collect::<Vec<_>>()
        );
        assert_eq!(bindings.resolve(press("item-2")).ok(), Some(Msg::Choose(2)));
        assert_eq!(bindings.resolve(press("join")).ok(), Some(Msg::Join));
    }
    for absent in [None, Some(false)] {
        let (screen, bindings) = options(&[1, 2], absent).into_parts();
        assert_eq!(json!(screen)["root"]["children"], json!([]));
        assert!(bindings.resolve(press("item-2")).is_err());
        assert!(bindings.resolve(press("join")).is_err());
    }
}

#[test]
fn submit_and_button_share_an_intent() {
    let (_, bindings) = view! { screen("Join") {
        submit_field("code","Code","").on_input(Msg::Edited).on_submit(Msg::Join);
        button("submit","Join").on_press(Msg::Join);
    } }
    .into_parts();
    for key in ["code", "submit"] {
        assert_eq!(bindings.resolve(press(key)).ok(), Some(Msg::Join));
    }
    assert_eq!(
        bindings
            .resolve(HostEvent::Input {
                key: "code".into(),
                value: "abc".into()
            })
            .ok(),
        Some(Msg::Edited("abc".into()))
    );
}

#[test]
#[should_panic(expected = "duplicate event source 'same' on screen 'Collision'")]
fn toolbar_and_body_cannot_share_an_event_key() {
    view! { screen("Collision") {
        button("same","A").on_press(Msg::Choose(1));
        toolbar { toolbar_item("same","B","plus").on_press(Msg::Choose(2)); }
    } }
    .into_parts();
}

#[derive(Default)]
struct Rebinding {
    mounted: MountedView<Msg>,
    selected: u8,
}
impl Application for Rebinding {
    fn update(&mut self, event: HostEvent) {
        if let Ok(Msg::Choose(n)) = self.mounted.dispatch(event) {
            self.selected = n;
        }
    }
    fn screen(&self) -> Screen {
        self.mounted.render(view! {screen("Actions"){
            button("pick","Pick").on_press(Msg::Choose(self.selected+1));
            if self.selected < 2 { button("temporary","Temporary").on_press(Msg::Choose(99)); }
        }})
    }
    fn snapshot(&self) -> Value {
        json!(self.selected)
    }
}
#[test]
fn engine_installs_bindings_on_empty_diffs_and_rejects_stale_sources() {
    let mut engine = Engine::default();
    let mut send = |req| {
        engine
            .reply(req, |_, _, _| Ok(Box::new(Rebinding::default())))
            .unwrap()
    };
    send(Request::Open {
        directory: ".".into(),
        snapshot: None,
        app: String::new(),
        incremental: true,
    });
    let dispatch = |route, key, base| Request::Dispatch {
        route,
        event: press(key),
        base: Some(base),
    };
    assert_eq!(send(dispatch(0, "pick", 1))["changes"], json!([]));
    send(dispatch(6, "pick", 2));
    assert_eq!(send(Request::Snapshot), json!(1));
    send(dispatch(0, "pick", 3));
    assert_eq!(send(Request::Snapshot), json!(2));
    send(dispatch(0, "temporary", 4));
    assert_eq!(send(Request::Snapshot), json!(2));
}

#[test]
fn toolbar_can_use_an_earlier_local_and_components_can_return_a_single_leaf() {
    fn choice() -> ViewNode<Msg> {
        view! { button("single", "Single").on_press(Msg::Choose(1)) }
    }
    let (_, table) = view! { screen("Toolbar") {
        let action = Msg::Choose(3);
        choice();
        toolbar { toolbar_item("action","Action","plus").on_press(action); }
    } }
    .into_parts();
    assert_eq!(table.resolve(press("action")).ok(), Some(Msg::Choose(3)));
    assert_eq!(table.resolve(press("single")).ok(), Some(Msg::Choose(1)));
}
#[test]
#[should_panic(expected = "duplicate event source")]
fn a_legacy_button_cannot_emit_another_widgets_action() {
    view! { screen("Legacy") {
        row("first") { erosion_ui::widgets::button("collision","Legacy"); }
        row("second") { button("collision","Bound").on_press(Msg::Join); }
    } }
    .into_parts();
}

#[test]
fn mapped_sections_forward_payloads_and_replace_bindings_on_render() {
    let child = || -> ViewScreen<Msg> {
        view! { screen("Editor") {
            field("draft", "Title", "").on_input(Msg::Edited);
            toolbar { toolbar_item("save", "Save", "plus").on_press(Msg::Join); }
        } }
    };
    let mounted = MountedView::default();
    assert_eq!(json!(mounted.render(child().map_msg(Some).map_msg(Box::new))),
               json!(child().into_parts().0));
    let edit = HostEvent::Input { key: "draft".into(), value: "a title".into() };
    assert_eq!(mounted.dispatch(edit).ok().as_deref(), Some(&Some(Msg::Edited("a title".into()))));
    assert_eq!(mounted.dispatch(press("save")).ok().as_deref(), Some(&Some(Msg::Join)));
    assert!(matches!(mounted.dispatch(HostEvent::Back), Err(HostEvent::Back)));
    mounted.render(screen("List"));
    assert!(matches!(mounted.dispatch(press("save")), Err(HostEvent::Press { key }) if key == "save"));
}
