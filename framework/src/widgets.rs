use crate::{
    design::{Border, Colors, Insets, Role, Style, SurfaceColor, Theme},
    Control, Node, Screen,
};

pub fn text(key: &str, text: impl Into<String>, role: Role) -> Node {
    Control::Text { error_style: false, label: text.into() }.key(key).styled(Style {
        role,
        ..Style::default()
    })
}

pub fn button(key: &str, label: &str) -> Node {
    Control::Button {
        icon: None,
        label: label.into(),
        enabled: true,
    }
    .key(key)
}

pub fn field(key: &str, label: &str, value: &str) -> Node {
    Control::Field {
        label: label.into(),
        value: value.into(),
    }
    .key(key)
}

pub fn row(key: &str, children: Vec<Node>) -> Node {
    Control::Row { children }.key(key).styled(Style {
        spacing: Some(4),
        ..Style::default()
    })
}

pub fn column(key: &str, children: impl Into<Vec<Node>>) -> Node {
    Control::Column {
        children: children.into(),
    }
    .key(key)
}

pub fn scroll(key: &str, children: impl Into<Vec<Node>>) -> Node {
    Control::Scroll {
        children: children.into(),
    }
    .key(key)
}

pub fn overlay(key: &str, children: impl Into<Vec<Node>>) -> Node {
    Control::Overlay {
        children: children.into(),
    }
    .key(key)
}

/// Wrap intrinsic-width children onto successive lines with equal horizontal and vertical gaps.
pub fn flow(key: &str, gap: u16, children: impl Into<Vec<Node>>) -> Node {
    Control::Flow {
        gap,
        children: children.into(),
    }
    .key(key)
}

pub fn image(key: &str, label: impl Into<String>, asset: impl Into<String>) -> Node {
    Control::Image {
        label: label.into(),
        asset: asset.into(),
    }
    .key(key)
}

/// Import this trait to chain changes to a node's existing style.
/// Repeating a modifier gives the last call precedence.
///
/// ```
/// use erosion_ui::{design::{Role, Style}, widgets::{text, ViewModifiers}};
/// let node = text("heading", "Welcome", Role::Title).rounded(8).surface().rounded(16);
/// let expected = text("heading", "Welcome", Role::Title).styled(Style {
///     role: Role::Title, surface: true, radius: 16, ..Style::default()
/// });
/// assert!(node == expected);
/// ```
pub trait ViewModifiers: Sized {
    fn elevation(self, level: crate::design::Elevation) -> Self;
    fn surface(self) -> Self;
    fn rounded(self, radius: u16) -> Self;
    fn padding(self, inset: impl Into<Insets>) -> Self;
    fn margin(self, inset: impl Into<Insets>) -> Self;
    fn border(self, width: u16, color: SurfaceColor) -> Self;
    fn background(self, color: SurfaceColor) -> Self;
    fn spacing(self, gap: u16) -> Self;
    fn height(self, height: u16) -> Self;
    fn presence(self, value: crate::design::Presence) -> Self;
    fn animate_layout(self, value: crate::design::Motion) -> Self;
    fn feedback(self, event_id: u64, effect: crate::design::Feedback) -> Self;
    fn motion(self, value: crate::design::Motion) -> Self;
    fn scale(self, value: f32) -> Self;
    fn rotation(self, degrees: f32) -> Self;
    fn translation_x(self, value: i16) -> Self;
    fn flexible(self) -> Self;
}

impl ViewModifiers for Node {
    fn elevation(mut self, level: crate::design::Elevation) -> Self {
        self.style.get_or_insert_with(Style::default).elevation = Some(level);
        self
    }
    fn surface(mut self) -> Self {
        self.style.get_or_insert_with(Style::default).surface = true;
        self
    }
    fn rounded(mut self, radius: u16) -> Self {
        self.style.get_or_insert_with(Style::default).radius = radius;
        self
    }
    fn padding(mut self, inset: impl Into<Insets>) -> Self {
        self.style.get_or_insert_with(Style::default).padding_edges = Some(inset.into());
        self
    }
    fn margin(mut self, inset: impl Into<Insets>) -> Self {
        self.style.get_or_insert_with(Style::default).margin = Some(inset.into());
        self
    }
    fn border(mut self, width: u16, color: SurfaceColor) -> Self {
        self.style.get_or_insert_with(Style::default).border = Some(Border { width, color });
        self
    }
    fn background(mut self, color: SurfaceColor) -> Self {
        self.style.get_or_insert_with(Style::default).surface_color = Some(color);
        self
    }
    fn spacing(mut self, gap: u16) -> Self {
        self.style.get_or_insert_with(Style::default).spacing = Some(gap);
        self
    }
    fn height(mut self, height: u16) -> Self {
        self.style.get_or_insert_with(Style::default).height = Some(height);
        self
    }
    fn presence(mut self, value: crate::design::Presence) -> Self {
        self.style.get_or_insert_with(Style::default).presence = Some(value);
        self
    }
    fn animate_layout(mut self, value: crate::design::Motion) -> Self {
        self.style.get_or_insert_with(Style::default).layout_motion = Some(value);
        self
    }
    fn feedback(mut self, event_id: u64, effect: crate::design::Feedback) -> Self {
        self.style.get_or_insert_with(Style::default).feedback = Some(crate::design::MotionFeedback { event_id, effect });
        self
    }
    fn motion(mut self, value: crate::design::Motion) -> Self {
        self.style.get_or_insert_with(Style::default).motion = Some(value);
        self
    }
    fn scale(mut self, value: f32) -> Self {
        self.style.get_or_insert_with(Style::default).scale = Some(value);
        self
    }
    fn rotation(mut self, degrees: f32) -> Self {
        self.style.get_or_insert_with(Style::default).rotation = Some(degrees);
        self
    }
    fn translation_x(mut self, value: i16) -> Self {
        self.style.get_or_insert_with(Style::default).translation_x = Some(value);
        self
    }
    fn flexible(mut self) -> Self {
        self.style.get_or_insert_with(Style::default).flex = true;
        self
    }
}

pub fn screen(title: &str, theme: Theme, children: Vec<Node>) -> Screen {
    Screen {
        toolbar: Vec::new(),

        title: title.into(),
        busy: false,
        root: Control::Column { children }.key("root").styled(Style {
            theme: Some(theme),
            spacing: Some(8),
            padding: 12,
            ..Style::default()
        }),
    }
}

pub const fn theme(
    light_bg: &'static str,
    light_accent: &'static str,
    dark_bg: &'static str,
    dark_accent: &'static str,
) -> Theme {
    Theme {
        light: Colors {
            background: light_bg,
            surface: "#FFFFFF",
            text: "#171923",
            secondary: "#4B5265",
            accent: light_accent,
            error: "#A62630",
        },
        dark: Colors {
            background: dark_bg,
            surface: "#252934",
            text: "#F6F7FD",
            secondary: "#B9C2D7",
            accent: dark_accent,
            error: "#FFABB0",
        },
    }
}

/// A native screen using Erosion's Chalk and Basalt appearances.
pub fn strata_screen(title: &str, children: Vec<Node>) -> Screen {
    let mut page = screen(title, Theme::STRATA, children);
    if let Some(style) = page.root.style.as_mut() {
        style.strata = Some(crate::design::Strata {
            button_radius: 12,
            button_height: 48,
            button_padding_horizontal: 8,
            button_padding_vertical: 4,
            card_radius: 16,
            light_on_accent: "#FFFBF2",
            dark_on_accent: "#242D2A",
            light_positive: "#41665C",
            dark_positive: "#A8C6B7",
        });
        style.padding = 16;
    }
    page
}
