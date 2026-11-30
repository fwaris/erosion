use erosion_carousel::carousel;
use erosion_ui::{
    declarative::{button, screen, MountedView},
    view, HostEvent,
};
use serde_json::json;

#[derive(Clone, Debug, PartialEq)]
enum Local {
    Selected(String),
    Buy,
}

#[test]
fn maps_slide_buttons_and_decodes_only_matching_control_events() {
    let view = view! { screen("Shop") {
        carousel("featured").on_selection_changed(Local::Selected)
            .slide("boots", button("buy", "Buy").on_press(Local::Buy));
    }};
    let mounted = MountedView::default();
    mounted.render(view.map_msg(Some));
    assert!(matches!(
        mounted.dispatch(HostEvent::Press { key: "buy".into() }),
        Ok(Some(Local::Buy))
    ));
    let event = |version, payload| HostEvent::ControlEvent {
        key: "featured".into(),
        library: "dev.erosion.carousel".into(),
        control: "carousel".into(),
        version,
        event: "SelectionChanged".into(),
        payload,
    };
    assert!(
        matches!(mounted.dispatch(event(1,json!("boots"))),Ok(Some(Local::Selected(id))) if id=="boots")
    );
    assert!(mounted.dispatch(event(1, json!(false))).is_err());
    assert!(mounted.dispatch(event(2, json!("boots"))).is_err());
    mounted.render(screen("Done"));
    assert!(mounted.dispatch(event(1, json!("boots"))).is_err());
}
