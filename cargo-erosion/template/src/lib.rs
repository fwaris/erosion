use erosion_ui::{
    app::ErosionApp,
    declarative::{button, screen, text, ViewScreen},
    design::Role,
    erosion_app,
    view,
};

#[derive(Default)]
struct Model {
    count: u64,
}

#[derive(Clone)]
enum Msg {
    Increment,
}

fn update(model: &Model, msg: Msg) -> Model {
    match msg {
        Msg::Increment => Model {
            count: model.count.saturating_add(1),
        },
    }
}

impl ErosionApp for Model {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) {
        *self = update(self, msg);
    }

    fn view(&self) -> ViewScreen<Msg> {
        view! {
            screen(include_str!("../app-name.txt")) {
                text("count", format!("Count: {}", self.count), Role::Title);
                button("increment", "Increment").on_press(Msg::Increment);
            }
        }
    }
}

erosion_app!("app-@PACKAGE@", |_directory, _snapshot| Model::default());

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn increment_updates_count() {
        let model = update(&Model::default(), Msg::Increment);
        assert_eq!(model.count, 1);
    }
}
