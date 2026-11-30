use erosion_carousel::carousel;
use erosion_ui::{
    declarative::{self as d, ViewScreen},
    design::Role,
    view,
};
use erosion_webview::{web_view, BlockedPage, LoadFailure, LoadedPage, Page};

pub struct Model {
    slides: Vec<&'static str>,
    selected: String,
    counts: u32,
    page: Page,
    status: String,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            slides: vec!["boots", "guide", "gloves"],
            selected: "boots".into(),
            counts: 0,
            page: Page::html(include_str!("plugin_manual.html")),
            status: "Loading".into(),
        }
    }
}
#[derive(Clone)]
pub enum Msg {
    Selected(String),
    Count,
    Rotate,
    Remove,
    Restore,
    Document(Page),
    Loaded(LoadedPage),
    Failed(LoadFailure),
    Blocked(BlockedPage),
}
impl Model {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Selected(key) if self.slides.contains(&key.as_str()) => self.selected = key,
            Msg::Selected(_) => (),
            Msg::Document(page) => {
                self.page = page;
                self.status = "Loading".into();
            }
            Msg::Count => self.counts += 1,
            Msg::Rotate if !self.slides.is_empty() => self.slides.rotate_right(1),
            Msg::Rotate => (),
            Msg::Restore => { self.slides = vec!["boots", "guide", "gloves"]; self.selected = "boots".into(); }
            Msg::Remove => {
                self.slides.retain(|k| *k != self.selected);
                self.selected = self.slides.first().copied().unwrap_or("").into();
            }
            Msg::Loaded(page) => self.status = if page.url == "about:blank" { "Equipment guide loaded".into() } else { format!("Loaded {}",page.url) },
            Msg::Failed(e) => self.status = format!("Could not load: {}", e.reason),
            Msg::Blocked(e) => self.status = format!("Blocked {}", e.url),
        }
    }
    pub fn view(&self) -> ViewScreen<Msg> {
        let mut cards = carousel("products")
            .selected(Some(self.selected.clone()))
            .on_selection_changed(Msg::Selected);
        for key in &self.slides {
            cards = match *key {
                "guide" => cards.slide(
                    key,
                    web_view(
                        "slide-guide",
                        Page::html(include_str!("plugin_fit.html")),
                    ),
                ),
                "boots" => cards.slide(
                    key,
                    view! { d::fragment() {
                        d::text("boots-detail", "Choose short studs for firm, dry ground.", Role::Body);
                        d::button("buy-boots", "Buy boots").on_press(Msg::Count);
                    } },
                ),
                _ => cards.slide(key, d::text("glove-label", "A glove should close comfortably around the ball. Check the fit with your throwing partner.", Role::Body)),
            };
        }
        let title = match self.selected.as_str() {
            "boots" => "Field boots",
            "guide" => "Sizing guide",
            "gloves" => "Field gloves",
            _ => "Equipment",
        };
        view! { d::screen("Plugin controls") {
            d::text("carousel-heading", "Carousel", Role::Title);
            d::text("selection", title, Role::Accent);
            cards;
            if self.slides.is_empty() {
                d::button("restore-slides", "Restore slides").icon("↺").on_press(Msg::Restore);
            } else {
                d::row("slide-actions") {
                    d::button("rotate-slides", "Reorder").icon("⇄").on_press(Msg::Rotate);
                    d::button("remove-slide", "Remove").icon("−").on_press(Msg::Remove);
                }
            }
            d::text("webview-heading", "WebView", Role::Title);
            web_view("manual",self.page.clone())
                .on_loaded(Msg::Loaded).on_load_failed(Msg::Failed).on_blocked(Msg::Blocked);
            d::text("page-status",&self.status,Role::Secondary);
            d::row("document-actions") {
                d::button("show-manual","Read guide").icon("↺").on_press(Msg::Document(Page::html(include_str!("plugin_manual.html"))));
                d::button("increment", &format!("Count: {}",self.counts)).icon("+").on_press(Msg::Count);
            }
            d::row("navigation-examples") {
                d::button("test-redirect","Blocked redirect").on_press(Msg::Document(Page::html(include_str!("plugin_redirect.html"))));
                d::button("test-load-error","Invalid address").on_press(Msg::Document(Page::https("relative-path")));
            }
        }}
    }
}
