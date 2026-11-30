use crate::capabilities::Coordinate;
use serde::Serialize;

#[derive(Serialize, PartialEq)]
pub struct Map {
    pub center: Coordinate,
    pub zoom: f64,
    pub recenter: u64,
    pub pins: Vec<MapPin>,
    pub overlays: Vec<MapOverlay>,
}

#[derive(Serialize, PartialEq)]
pub struct MapPin {
    pub id: u32,
    pub title: String,
    pub point: Coordinate,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glyph: Option<String>,
}

#[derive(Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MapOverlay {
    LineWithEndpoint {
        start: Coordinate,
        end: Coordinate,
        radius_m: f64,
        color: String,
        label: String,
    },
    Polyline { points: Vec<Coordinate>, color: String },
    Circle {
        center: Coordinate,
        radius_m: f64,
        color: String,
        label: String,
    },
}
