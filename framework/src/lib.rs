use serde::{Deserialize, Serialize};
pub mod canvas;
pub mod channel;
pub mod commands;
pub mod design;
pub mod map;
pub mod runtime;
pub mod widgets;

/// Constructs a keyed UI node. Container brackets accept any expression yielding a node.
///
/// ```
/// use erosion_ui::{ui, widgets::button};
/// let form = ui!("form" => Column [
///     ui!("volume" => Slider { label: "Volume".into(), value: 35 }),
///     button("save", "Save"),
/// ]);
/// assert_eq!(form.key(), "form");
/// ```
#[macro_export]
macro_rules! ui {
    ($key:expr => $kind:ident { $($fields:tt)* }) => {
        $crate::Control::$kind { $($fields)* }.key($key)
    };
    ($key:expr => $kind:ident [ $($child:expr),* $(,)? ]) => {
        $crate::Control::$kind { children: ::std::vec![$($child),*] }.key($key)
    };
}
use design::{Point, PointerPhase, SpeechState, Style};

#[derive(Serialize, PartialEq)]
pub struct Screen {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub toolbar: Vec<ToolbarAction>,

    pub title: String,
    pub root: Node,
    pub busy: bool,
}

#[derive(Serialize, PartialEq)]
pub struct ToolbarAction {
    pub key: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<design::Bubble>,
}

#[derive(Serialize, PartialEq)]
pub struct Item {
    pub id: u32,
    pub label: String,
}

#[derive(Default, Serialize, PartialEq)]
struct Accessibility {
    #[serde(skip_serializing_if = "Vec::is_empty", rename = "accessibility_actions")]
    actions: Vec<(&'static str, &'static str)>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "accessibility_hint")]
    hint: Option<&'static str>,
}

/// One keyed element in the native screen tree. Rust input bindings live in the declarative view.
#[derive(Serialize, PartialEq)]
pub struct Node {
    key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    style: Option<Style>,
    #[serde(flatten)]
    accessibility: Accessibility,
    #[serde(flatten)]
    control: Control,
}

#[derive(Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Control {
    PluginControl {
        library: &'static str,
        control: &'static str,
        version: u32,
        props: serde_json::Value,
        children: Vec<Node>,
    },
    RtcVideo { local: bool },
    /// An app-provided native view. The renderer interprets its own properties.
    NativeSurface { renderer: &'static str, properties: serde_json::Value },
    Map(map::Map),
    Text {
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        error_style: bool,
        label: String,
    },
    Field {
        label: String,
        value: String,
    },
    /// Single-line input that sends a press for its key when the keyboard submits.
    SubmitField { label: String, value: String },
    ActionCard { label: String, subtitle: String, icon: &'static str },
    /// Read-only text grouped with a copy affordance. Press delivers the node key.
    CopyField { label: String, value: String, copied: bool },
    IconButton { label: &'static str, icon: &'static str, selected: bool, filled: bool },
    Button {
        #[serde(rename = "button_icon", skip_serializing_if = "Option::is_none")]
        icon: Option<&'static str>,
        label: String,
        enabled: bool,
    },
    Switch {
        label: String,
        checked: bool,
    },
    Date {
        label: String,
        value: String,
    },
    Dropdown { label: String, items: Vec<Item>, selected: u32 },
    List {
        items: Vec<Item>,
    },
    Row {
        children: Vec<Node>,
    },
    Column {
        children: Vec<Node>,
    },
    Overlay {
        children: Vec<Node>,
    },
    Flow {
        gap: u16,
        children: Vec<Node>,
    },
    Scroll {
        children: Vec<Node>,
    },
    Slider {
        label: String,
        value: u16,
    },
    Progress {
        label: String,
        value: u16,
    },
    Image {
        label: String,
        asset: String,
    },
    Video {
        source: String,
        generation: u64,
    },
    Canvas(canvas::Canvas),
}

impl Control {
    pub fn key(self, key: impl Into<String>) -> Node {
        Node {
            key: key.into(),
            control: self,
            style: None,
            accessibility: Accessibility::default(),
        }
    }
}
impl Node {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn control(&self) -> &Control {
        &self.control
    }
    pub fn style(&self) -> Option<&Style> {
        self.style.as_ref()
    }
    pub fn style_mut(&mut self) -> Option<&mut Style> {
        self.style.as_mut()
    }

    pub fn with_accessibility_action(mut self, key: &'static str, label: &'static str) -> Self {
        self.accessibility.actions.push((key, label));
        self
    }

    pub fn accessibility_hint(mut self, hint: &'static str) -> Self {
        self.accessibility.hint = Some(hint);
        self
    }
    pub fn styled(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HostEvent {
    ControlEvent { key: String, library: String, control: String, version: u32, event: String, payload: serde_json::Value },
    Rtc { generation: u64, message: serde_json::Value },
    Tilt { roll: f64, pitch: f64 },
    MapHeading { key: String, degrees: f64 },
    MapIdle {
        key: String,
        center: capabilities::Coordinate,
        zoom: f64,
    },
    #[serde(skip)]
    CommandResult { id: u64, outcome: capabilities::Outcome },
    CapabilityResult {
        id: u64,
        outcome: capabilities::Outcome,
    },
    OpenUrl {
        url: String,
    },
    ReminderResult {
        id: u32,
        status: String,
    },
    /// Width available to the app window in logical points or dp.
    WindowResized {
        width: u32,
    },
    Press {
        key: String,
    },
    Input {
        key: String,
        value: String,
    },
    Toggle {
        key: String,
        checked: bool,
    },
    Pick {
        key: String,
        id: u32,
    },
    Back,
    Poll,
    Slide {
        key: String,
        value: u16,
    },
    Pointer {
        key: String,
        phase: PointerPhase,
        points: Vec<Point>,
    },
    Speech {
        generation: u64,
        state: SpeechState,
        #[serde(default)]
        text: String,
    },
    Playback {
        key: String,
        generation: u64,
        state: String,
    },
    Lifecycle {
        foreground: bool,
    },
    Tick {
        millis: u64,
    },
}

pub mod capabilities;
pub mod changes;

/// A style function for text can only receive text properties.
#[derive(Default)]
pub struct TextStyle {
    pub error: bool,
}

impl TextStyle {
    pub fn label(self, key: &'static str, label: String) -> Node {
        Control::Text { label, error_style: self.error }.key(key)
    }
}

pub mod declarative;
pub use erosion_view_macro::view;

pub mod app;
