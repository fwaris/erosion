include!(concat!(env!("OUT_DIR"), "/carousel.rs"));

use erosion_ui::declarative::{column, plugin_control, Append, ViewNode};

pub struct Carousel<M> {
    key: String,
    selected: Option<String>,
    changed: Option<fn(String) -> M>,
    slides: Vec<ViewNode<M>>,
}

pub fn carousel<M>(key: &str) -> Carousel<M> {
    Carousel {
        key: key.into(),
        selected: None,
        changed: None,
        slides: Vec::new(),
    }
}
impl<M> Carousel<M> {
    pub fn selected(mut self, key: Option<String>) -> Self {
        self.selected = key;
        self
    }
    pub fn on_selection_changed(mut self, f: fn(String) -> M) -> Self {
        self.changed = Some(f);
        self
    }
    pub fn slide(mut self, key: &str, content: impl Append<ViewNode<M>>) -> Self {
        let mut children = Vec::new();
        content.append(&mut children);
        self.slides.push(column(key).with_children(children));
        self
    }
}
impl<M: 'static> Append<ViewNode<M>> for Carousel<M> {
    fn append(self, nodes: &mut Vec<ViewNode<M>>) {
        let changed = self.changed;
        plugin_control::<Contract, _>(
            &self.key,
            Props {
                selected: self.selected,
            },
            move |Event::SelectionChanged(id)| changed.map(|f| f(id)),
        )
        .plugin_children(self.slides)
        .append(nodes)
    }
}
