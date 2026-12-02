use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidthClass {
    #[default]
    Compact,
    Wide,
}

impl WidthClass {
    /// Classify a window width in dp (Android) or points (iOS).
    pub fn from_width(width: u32) -> Self {
        if width >= 600 {
            Self::Wide
        } else {
            Self::Compact
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Body,
    Title,
    Secondary,
    Accent,
    Error,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    #[default]
    Fill,
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Colors {
    pub background: &'static str,
    pub surface: &'static str,
    pub text: &'static str,
    pub secondary: &'static str,
    pub accent: &'static str,
    pub error: &'static str,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Theme {
    pub light: Colors,
    pub dark: Colors,
}

/// Shared control metrics and action foregrounds for the Strata starter style.
#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Strata {
    pub button_radius: u16,
    pub button_height: u16,
    pub button_padding_horizontal: u16,
    pub button_padding_vertical: u16,
    pub card_radius: u16,
    pub light_on_accent: &'static str,
    pub dark_on_accent: &'static str,
    pub light_positive: &'static str,
    pub dark_positive: &'static str,
}

impl Theme {
    pub const STRATA: Self = Self {
        light: Colors {
            background: "#FAF4E7",
            surface: "#FFFBF2",
            text: "#242D2A",
            secondary: "#526259",
            accent: "#AA4429",
            error: "#A0293A",
        },
        dark: Colors {
            background: "#242D2A",
            surface: "#303B36",
            text: "#FAF4E7",
            secondary: "#C4CEC5",
            accent: "#F2AB79",
            error: "#FFABB0",
        },
    };
}
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner { TopLeft, TopRight, BottomLeft, BottomRight, BottomCenter, Center }

/// A fixed-size control inset from a corner of its overlay parent, in logical units.
#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct OverlayPlacement {
    pub corner: Corner,
    pub width: u16,
    pub height: u16,
    pub inset: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub horizontal_inset: Option<u16>,
}

/// Nonnegative logical units. Start and end follow the interface layout direction.
///
/// ```
/// use erosion_ui::design::Insets;
/// let edges = Insets { top: 4, end: 12, bottom: 4, start: 12 };
/// assert_eq!(Insets::from((12, 4)), edges);
/// assert_eq!(Insets::from((4, 12, 4, 12)), edges);
/// assert_eq!(Insets::from(0), Insets::default());
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Insets {
    pub top: u16,
    pub end: u16,
    pub bottom: u16,
    pub start: u16,
}

impl From<u16> for Insets {
    fn from(all: u16) -> Self { (all, all).into() }
}

impl From<(u16, u16)> for Insets {
    /// Horizontal, vertical.
    fn from((horizontal, vertical): (u16, u16)) -> Self {
        (vertical, horizontal, vertical, horizontal).into()
    }
}

impl From<(u16, u16, u16, u16)> for Insets {
    /// Top, end, bottom, start.
    fn from((top, end, bottom, start): (u16, u16, u16, u16)) -> Self {
        Self { top, end, bottom, start }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Border {
    pub width: u16,
    pub color: SurfaceColor,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
pub struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_badge: Option<TitleBadge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<OverlayPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_color: Option<SurfaceColor>,
    /// Optional surface fill for light and dark appearances.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface_color: Option<SurfaceColor>,
    /// Uniform child width for a flow, in logical units.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow_item_width: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elevation: Option<Elevation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strata: Option<Strata>,
    pub role: Role,
    pub surface: bool,
    pub padding: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding_edges: Option<Insets>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin: Option<Insets>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
    pub spacing: Option<u16>,
    pub radius: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u16>,
    pub flex: bool,
    pub alignment: Alignment,
    pub opacity: Option<f32>,
    pub translation_y: Option<i16>,
    pub motion: Option<Motion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation_x: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence: Option<Presence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout_motion: Option<Motion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feedback: Option<MotionFeedback>,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct TitleBadge {
    pub asset: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct SurfaceColor {
    pub light: &'static str,
    pub dark: &'static str,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Elevation {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Presence {
    pub enter: Option<PresenceEffect>,
    pub exit: Option<PresenceEffect>,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PresenceEffect { Fade, FadeSlide, SlowFade }

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Feedback { Pulse, Shake }

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct MotionFeedback {
    #[serde(serialize_with = "feedback_id")]
    pub event_id: u64,
    pub effect: Feedback,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
pub struct Motion {
    pub duration_ms: u16,
    pub easing: Easing,
}

// Android JSON numbers above Long.MAX_VALUE lose integer precision.
fn feedback_id<S: serde::Serializer>(id: &u64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(id)
}

impl Default for Motion {
    fn default() -> Self {
        Self { duration_ms: 180, easing: Easing::EaseOut }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    Linear,
    EaseInOut,
    EaseOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// A passive toolbar callout. All dimensions use logical units. Tail coordinates
/// are relative to the tip, with positive y pointing down toward the label.
#[derive(Clone, PartialEq, Serialize)]
pub struct Bubble {
    pub text: String,
    pub fill: &'static str,
    pub ink: &'static str,
    pub radius: u16,
    pub horizontal_padding: u16,
    pub vertical_padding: u16,
    pub tail_height: u16,
    pub tail: CanvasPath,
}

impl Bubble {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            fill: "#F4D89B",
            ink: "#332813",
            radius: 14,
            horizontal_padding: 14,
            vertical_padding: 6,
            tail_height: 10,
            tail: CanvasPath::new(0., 0.)
                .quad_to(0., 5., 10., 11.)
                .line_to(-10., 11.)
                .quad_to(-3., 5., 0., 0.)
                .close(),
        }
    }
}

/// A vector outline in canvas coordinates. Use `move_to` to start another contour.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CanvasPath(Vec<PathCommand>);

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum PathCommand {
    Move {
        x: f32,
        y: f32,
    },
    Line {
        x: f32,
        y: f32,
    },
    Quad {
        cx: f32,
        cy: f32,
        x: f32,
        y: f32,
    },
    Cubic {
        cx1: f32,
        cy1: f32,
        cx2: f32,
        cy2: f32,
        x: f32,
        y: f32,
    },
    Close,
}

impl CanvasPath {
    pub fn new(x: f32, y: f32) -> Self {
        Self(vec![PathCommand::Move { x, y }])
    }
    pub fn move_to(mut self, x: f32, y: f32) -> Self {
        self.0.push(PathCommand::Move { x, y });
        self
    }
    pub fn line_to(mut self, x: f32, y: f32) -> Self {
        self.0.push(PathCommand::Line { x, y });
        self
    }
    pub fn quad_to(mut self, cx: f32, cy: f32, x: f32, y: f32) -> Self {
        self.0.push(PathCommand::Quad { cx, cy, x, y });
        self
    }
    pub fn cubic_to(mut self, cx1: f32, cy1: f32, cx2: f32, cy2: f32, x: f32, y: f32) -> Self {
        self.0.push(PathCommand::Cubic {
            cx1,
            cy1,
            cx2,
            cy2,
            x,
            y,
        });
        self
    }
    pub fn close(mut self) -> Self {
        self.0.push(PathCommand::Close);
        self
    }
    /// Four cubic quarter arcs, centered at (x, y).
    pub fn circle(x: f32, y: f32, radius: f32) -> Self {
        // Tangent control distance for a cubic approximation of a quarter circle.
        let d = radius * 0.552_284_8;
        Self::new(x + radius, y)
            .cubic_to(x + radius, y + d, x + d, y + radius, x, y + radius)
            .cubic_to(x - d, y + radius, x - radius, y + d, x - radius, y)
            .cubic_to(x - radius, y - d, x - d, y - radius, x, y - radius)
            .cubic_to(x + d, y - radius, x + radius, y - d, x + radius, y)
            .close()
    }
    /// Fill with the nonzero winding rule. Open contours are implicitly closed.
    pub fn fill(self, color: impl Into<String>) -> Draw {
        Draw::Path {
            path: self,
            color: color.into(),
            paint: PathPaint::Fill,
        }
    }
    pub fn stroke(self, color: impl Into<String>, width: f32) -> Draw {
        Draw::Path {
            path: self,
            color: color.into(),
            paint: PathPaint::Stroke { width },
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "paint", rename_all = "snake_case")]
pub enum PathPaint {
    Fill,
    Stroke { width: f32 },
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasFont {
    pub family: String,
    pub style: String,
    /// Horizontal and vertical anchor fractions (0 = start, 1 = end).
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub rotation: i16,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Draw {
    /// Text anchored at (x, y), sized and rotated in canvas document coordinates.
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        color: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        font: Option<CanvasFont>,
    },
    /// A PNG encoded as base64, positioned at its top-left corner.
    Image {
        x: i32, y: i32, width: u32, height: u32, png: String,
    },
    Path {
        path: CanvasPath,
        color: String,
        #[serde(flatten)]
        paint: PathPaint,
    },
    Stroke {
        points: Vec<Point>,
        color: String,
        width: f32,
    },
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: String,
    },
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerPhase {
    Begin,
    Move,
    End,
    Cancel,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechState {
    Listening,
    Partial,
    Final,
    Denied,
    Unavailable,
    Error,
}
