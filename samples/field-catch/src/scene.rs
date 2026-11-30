use super::*;
use crate::ar::{ArField, ArFlightPath};
use erosion_ui::map::{Map, MapOverlay, MapPin};

const AR_KEYFRAME_MS: u64 = 250;

fn ar_flight_path(model: &Model, field: game::Field) -> Option<ArFlightPath> {
    let Turn::InFlight { flight, .. } = model.game.turn()? else {
        return None;
    };
    let duration_ms = physics::duration_ms(flight.aim.power);
    let points = (0..=duration_ms.div_ceil(AR_KEYFRAME_MS))
        .map(|index| {
            let ms = (index * AR_KEYFRAME_MS).min(duration_ms);
            let (point, sample) = field.sample(flight, flight.launched_at.saturating_add(ms));
            let [east, north] = game::offsets(field.origin, point);
            [east, sample.height, north]
        })
        .collect();
    Some(ArFlightPath {
        id: format!(
            "{}:{}:{}:{}",
            model.match_id,
            model.game.number(),
            model.game.attempt(),
            flight.wind_seed
        ),
        elapsed_ms: model
            .game_clock()
            .saturating_sub(flight.launched_at)
            .min(duration_ms),
        duration_ms,
        step_ms: AR_KEYFRAME_MS,
        points,
    })
}

// Both native surfaces use this snapshot of the same simulation instant.
pub(super) struct FieldScene {
    pub status: Option<String>,
    pub map: Map,
    pub ar: Option<Control>,
    pub distance: Option<String>,
}
pub(super) fn field_scene(model: &Model, field: game::Field) -> FieldScene {
    let anchor = field.origin;
    let mut pins = vec![MapPin {
        id: 1,
        glyph: None,
        title: "Catcher".into(),
        point: field.position,
    }];
    let landing = model.game.landing().map(|hit| hit.landing);
    let (ball, height, status) = match model.game.turn() {
        Some(Turn::InFlight { flight, .. }) => {
            let (point, sample) = field.sample(flight, model.game_clock());
            (
                point,
                sample.height,
                Some(format!(
                    "{:.1} m high · {:.0} m from catcher",
                    sample.height, game::distance(field.position, point)
                )),
            )
        }
        Some(Turn::CatchWindow { throw, .. }) => (throw.landing, 0., None),
        _ => (field.spawn(), 0., None),
    };
    if let Some(point) = landing {
        pins.push(MapPin {
            id: 2,
            glyph: Some("🚩".into()),
            title: "Landing flag · catch zone".into(),
            point,
        });
    } else {
        pins.push(MapPin {
            id: 3,
            glyph: Some("🟠".into()),
            title: status.as_deref().unwrap_or("Ball").into(),
            point: ball,
        });
    }

    let remaining = model.game.remaining(model.game_clock());
    let ar = model
        .location
        .fix()
        .filter(|_| model.ar != ArMode::Map)
        .map(|fix| {
            let [e, n] = game::offsets(anchor, ball);
            // Native renderers interpolate between two shared simulation samples.
            let next_ball = match model.game.turn() {
                Some(Turn::InFlight { flight, .. }) => {
                    let (point, sample) =
                        field.sample(flight, model.game_clock().saturating_add(80));
                    let [east, north] = game::offsets(anchor, point);
                    Some([east, sample.height, north])
                }
                _ => None,
            };
            let field = ArField {
                ball: [e, height, n],
                next_ball,
                sample_ms: 80,
                flight_path: ar_flight_path(model, field),
                share_view: model.share_ar,
                ball_scale: if landing.is_some() {
                    1. + 2.
                        * (game::WINDOW_MS.saturating_sub(remaining) as f64 / 600.).clamp(0., 1.)
                } else {
                    1.
                },
                landing: landing.map(|p| game::offsets(anchor, p)),
                observer: game::offsets(anchor, fix.point),
                latitude: fix.point.latitude,
                longitude: fix.point.longitude,
                fix_ms: if game::usable(fix, model.wall_ms) {
                    fix.timestamp_ms
                } else {
                    0
                },
                phase: match model.game.turn() {
                    Some(Turn::InFlight { .. }) => "flight",
                    Some(Turn::CatchWindow { .. }) => "landed",
                    _ => "aim",
                },
                radius: game::RADIUS_M,
            };
            Control::NativeSurface {
                renderer: "catch-field",
                properties: serde_json::json!(field),
            }
        });
    let viewport = model.viewport.unwrap_or(Viewport {
        center: anchor,
        zoom: 18.,
    });
    let mut overlays = Vec::new();
    if model.throwing() && matches!(model.game.turn(), Some(Turn::Aiming { .. })) {
        let length = field.rules.distance(model.power);
        let tip = game::target(ball, model.bearing, length);
        overlays.push(MapOverlay::LineWithEndpoint {
            start: ball,
            end: tip,
            radius_m: 2.5,
            color: "#D44A22".into(),
            label: "Aim point".into(),
        });
    }
    if let Some(center) = landing {
        overlays.push(MapOverlay::Circle {
            center,
            radius_m: game::RADIUS_M,
            color: "#308552".into(),
            label: "Catch zone".into(),
        });
    }
    if let Some(radius_m) = field.accuracy_m.filter(|_| model.throwing()) {
        overlays.push(MapOverlay::Circle {
            center: field.position,
            radius_m,
            color: "#1976D2".into(),
            label: "GPS accuracy".into(),
        });
    }
    // Range rings keep an open field readable even when it has no mapped streets.
    for radius_m in [10., 25., 50.] {
        overlays.push(MapOverlay::Polyline {
            points: (0..=72)
                .map(|step| game::target(anchor, f64::from(step * 5), radius_m))
                .collect(),
            color: "#839882".into(),
        });
    }
    FieldScene {
        status,
        ar,
        map: Map {
            center: viewport.center,
            zoom: viewport.zoom,
            recenter: model.recenter,
            pins,
            overlays,
        },
        distance: landing.map(|p| format!("{:.0} m to target", game::distance(field.position, p))),
    }
}
