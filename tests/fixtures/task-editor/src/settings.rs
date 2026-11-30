use erosion_ui::{
    Control::{Button, Switch},
    Node,
};

pub fn form(fail_next: bool) -> Vec<Node> {
    vec![
        Switch {
            label: "Fail next save".into(),
            checked: fail_next,
        }
        .key("fail"),
        Button {
            icon: None,
            label: "Done".into(),
            enabled: true,
        }
        .key("close"),
    ]
}
