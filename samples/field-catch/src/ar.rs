use serde::Serialize;

/// Positions are in metres east, up and north of the ready location.
#[derive(Serialize, PartialEq)]
pub struct ArField {
    pub ball: [f64; 3],
    pub next_ball: Option<[f64; 3]>,
    pub sample_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flight_path: Option<ArFlightPath>,
    pub share_view: bool,
    pub ball_radius_m: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub landing_beacon_radius_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub landing: Option<[f64; 2]>,
    pub observer: [f64; 2],
    pub latitude: f64,
    pub longitude: f64,
    pub fix_ms: u64,
    pub phase: &'static str,
    pub radius: f64,
}

#[derive(Serialize, PartialEq)]
pub struct ArFlightPath {
    pub id: String,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
    pub step_ms: u64,
    pub points: Vec<[f64; 3]>,
}
