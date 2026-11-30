//! A read-only HTML or HTTPS document.
//! ```compile_fail
//! use erosion_webview::{web_view, Page};
//! web_view::<()>("docs", 42);
//! ```
//! ```compile_fail
//! use erosion_webview::{web_view, Page, LoadFailure};
//! web_view("docs", Page::html("")).on_loaded(|_: LoadFailure| ());
//! ```
//! ```compile_fail
//! use erosion_webview::{web_view, Page};
//! web_view::<()>("docs", Page::html("")).slide("first", "child");
//! ```
include!(concat!(env!("OUT_DIR"), "/webview.rs"));

use erosion_ui::declarative::{plugin_control, Append, ViewNode};

impl Page {
    pub fn html(s: impl Into<String>) -> Self {
        Self {
            kind: ContentKind::Html,
            value: s.into(),
        }
    }
    pub fn https(s: impl Into<String>) -> Self {
        Self {
            kind: ContentKind::Https,
            value: s.into(),
        }
    }
}
pub struct WebView<M> {
    key: String,
    props: Props,
    loaded: Option<fn(LoadedPage) -> M>,
    failed: Option<fn(LoadFailure) -> M>,
    blocked: Option<fn(BlockedPage) -> M>,
}
pub fn web_view<M>(key: &str, page: Page) -> WebView<M> {
    WebView {
        key: key.into(),
        props: Props {
            page,
            origins: Vec::new(),
        },
        loaded: None,
        failed: None,
        blocked: None,
    }
}
impl<M> WebView<M> {
    pub fn allowed_origins(mut self, origins: Vec<String>) -> Self {
        self.props.origins = origins;
        self
    }
    pub fn on_loaded(mut self, f: fn(LoadedPage) -> M) -> Self {
        self.loaded = Some(f);
        self
    }
    pub fn on_load_failed(mut self, f: fn(LoadFailure) -> M) -> Self {
        self.failed = Some(f);
        self
    }
    pub fn on_blocked(mut self, f: fn(BlockedPage) -> M) -> Self {
        self.blocked = Some(f);
        self
    }
}
impl<M: 'static> Append<ViewNode<M>> for WebView<M> {
    fn append(self, nodes: &mut Vec<ViewNode<M>>) {
        plugin_control::<Contract, _>(&self.key, self.props, move |e| match e {
            Event::Loaded(p) => self.loaded.map(|f| f(p)),
            Event::LoadFailed(p) => self.failed.map(|f| f(p)),
            Event::Blocked(p) => self.blocked.map(|f| f(p)),
        })
        .append(nodes)
    }
}
