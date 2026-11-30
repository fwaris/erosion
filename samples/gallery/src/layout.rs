use super::*;
use erosion_ui::design::{Alignment, SurfaceColor};

const SAGE: SurfaceColor = SurfaceColor {
    light: "#C6DED0",
    dark: "#38594B",
};
const CLAY: SurfaceColor = SurfaceColor {
    light: "#F2CDBA",
    dark: "#68493D",
};
const BLUE: SurfaceColor = SurfaceColor {
    light: "#C7DAEB",
    dark: "#3B536B",
};

fn panel(key: &str, label: &str, color: SurfaceColor, height: u16) -> Node {
    text(key, label, Role::Body).styled(Style {
        surface_color: Some(color),
        radius: 8,
        height: Some(height),
        alignment: Alignment::Center,
        ..Style::default()
    })
}

fn panels(group: &str) -> Vec<Node> {
    [("A", SAGE), ("B", CLAY), ("C", BLUE)]
        .into_iter()
        .map(|(label, color)| panel(&format!("{group}-{label}"), label, color, 36))
        .collect()
}

pub(super) fn view(width: WidthClass) -> Vec<Node> {
    let (arrangement, caption) = match width {
        WidthClass::Compact => (
            column("adaptive", panels("adaptive")),
            "Compact · panels stack vertically",
        ),
        WidthClass::Wide => (
            row("adaptive", panels("adaptive")),
            "Wide · panels sit side by side",
        ),
    };
    let mut tiles = panels("wrap");
    tiles.extend(
        [("D", SAGE), ("E", CLAY), ("F", BLUE)]
            .into_iter()
            .map(|(label, color)| panel(&format!("wrap-{label}"), label, color, 36)),
    );
    let fixed = |width| Style {
        flow_item_width: Some(width),
        ..Style::default()
    };
    vec![scroll(
        "scroll",
        [
            text("row-column-title", "Row and column", Role::Title),
            row("row", panels("row"))
                .margin((4, 2))
                .padding((12, 10, 8, 6))
                .border(1, SurfaceColor { light: "#60746B", dark: "#A8BDB1" })
                .rounded(10),
            column("column", panels("column")),
            text("wrap-title", "Wrap", Role::Title),
            flow("wrap", 8, tiles).styled(fixed(88)),
            text("overlay-title", "Overlay", Role::Title),
            overlay(
                "overlay",
                [
                    panel("background", "Background", BLUE, 88),
                    flow("corner", 0, [panel("caption", "Caption", CLAY, 32)]).styled(fixed(84)),
                ],
            )
            .height(88),
            text("adaptive-title", "Adaptive layout", Role::Title),
            text("width-class", caption, Role::Secondary),
            arrangement,
        ],
    )
    .flexible()]
}
