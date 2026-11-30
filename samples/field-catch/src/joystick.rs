use super::*;
use erosion_ui::design::{CanvasPath, Corner, Draw, Point};
use erosion_ui::{
    declarative::{canvas, fragment, icon_button, overlay, Fragment},
    view,
};

const CENTER: f32 = 80.;
const RADIUS: f32 = 54.;

pub(super) fn aim_at(point: Point, previous: f64, map_heading: f64) -> Option<Aim> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    let east = point.x - CENTER;
    let north = CENTER - point.y;
    let radius = east.hypot(north);
    Some(Aim {
        bearing: if radius < 2. {
            previous
        } else {
            (map_heading + f64::from(east.atan2(north).to_degrees())).rem_euclid(360.)
        },
        power: f64::from((radius / RADIUS).min(1.)),
    })
}

fn compass(bearing: f64) -> &'static str {
    let sector = ((bearing.rem_euclid(360.) + 22.5) / 45.).floor() as usize;
    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][sector % 8]
}

pub(super) fn readout(bearing: f64, range: f64) -> String {
    format!("{} · {:.0}% power", compass(bearing), range * 100.)
}

pub(super) fn strip(bearing: f64, range: f64, tilt: bool) -> Fragment<Msg> {
    view! {
        fragment() {
                icon_button("calibrate", "Calibrate tilt", "tilt").selected(tilt).filled(true)
                    .anchored(Corner::TopLeft, 56, 56, 8).on_press(Msg::Calibrate);
                overlay("kick-controls").anchored(Corner::BottomCenter, 204, 104, 16) {
                    canvas("aim-stick", 160, 160).label("Aim puck").accessibility_hint("Drag farther from the center for more power").shapes(shapes(bearing, range))
                        .anchored(Corner::BottomLeft, 104, 104, 0)
                        .on_pointer(pointer_message)
                        .accessibility_action("west", "Rotate left", Msg::West)
                        .accessibility_action("east", "Rotate right", Msg::East)
                        .accessibility_action("near", "Shorter throw", Msg::Near)
                        .accessibility_action("far", "Longer throw", Msg::Far);
                    icon_button("throw", "Kick", "throw").filled(true).accessibility_hint("Kick ball in the aimed direction")
                        .anchored_with_insets(Corner::BottomRight, 88, 88, 0, 8).on_press(Msg::Kick);
                }
        }
    }
}

fn pointer_message(phase: erosion_ui::design::PointerPhase, points: Vec<Point>) -> Msg {
    let last = match phase {
        erosion_ui::design::PointerPhase::Cancel => None,
        _ => points.last().copied(),
    };
    Msg::AimAt(last)
}

fn shapes(bearing: f64, range: f64) -> Vec<Draw> {
    let angle = bearing.to_radians() as f32;
    let distance = RADIUS * range.clamp(0., 1.) as f32;
    let along = |r: f32| Point {
        x: CENTER + r * angle.sin(),
        y: CENTER - r * angle.cos(),
    };
    let puck = along(distance);
    let mut shapes = vec![
        CanvasPath::circle(CENTER, CENTER, 78.).stroke("#FFF3D6", 3.),
        CanvasPath::circle(CENTER, CENTER, 76.).stroke("#234839", 3.),
    ];
    let mut start = 0.;
    while start < distance {
        shapes.push(Draw::Stroke {
            points: vec![along(start), along((start + 5.).min(distance))],
            color: "#D44A22".into(),
            width: 3.,
        });
        start += 10.;
    }
    shapes.extend([
        CanvasPath::circle(CENTER, CENTER, 4.).fill("#D44A22"),
        CanvasPath::circle(puck.x, puck.y + 2., 22.).fill("#365244"),
        CanvasPath::circle(puck.x, puck.y, 22.).fill("#FFF3D6"),
        CanvasPath::circle(puck.x, puck.y, 20.).stroke("#536C58", 2.),
    ]);
    for y in [-4., 4.] {
        for x in [-8., 0., 8.] {
            shapes.push(CanvasPath::circle(puck.x + x, puck.y + y, 2.4).fill("#536C58"));
        }
    }
    shapes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compass_wraps_and_changes_at_sector_boundaries() {
        for (angle, name) in [
            (-45., "NW"),
            (-22.5, "N"),
            (22.49, "N"),
            (22.5, "NE"),
            (360., "N"),
        ] {
            assert_eq!(compass(angle), name);
        }
    }
    #[test]
    fn direction_and_throw_length_follow_the_stick() {
        for (x, y, bearing, range) in [
            (80., 80., 42., 0.),
            (80., 17., 0., 1.),
            (CENTER + RADIUS / 2., CENTER, 90., 0.5),
            (80., 160., 180., 1.),
            (17., 80., 270., 1.),
        ] {
            let aim = aim_at(Point { x, y }, 42., 0.).unwrap();
            assert!((aim.bearing - bearing).abs() < 0.001 && (aim.power - range).abs() < 0.001);
        }
    }
}
