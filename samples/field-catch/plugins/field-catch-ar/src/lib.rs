//! Field Catch's native AR viewport. Positions are metres east, up and north.
include!(concat!(env!("OUT_DIR"), "/field.rs"));

use erosion_ui::declarative::{plugin_control, ViewNode};

impl From<[f64; 2]> for GroundPoint {
    fn from([east, north]: [f64; 2]) -> Self {
        Self { east, north }
    }
}
impl From<[f64; 3]> for Position {
    fn from([east, up, north]: [f64; 3]) -> Self {
        Self { east, up, north }
    }
}

pub fn field_view<M>(key: &str, props: Props) -> ViewNode<M, Contract> {
    plugin_control::<Contract, _>(key, props, |event| match event {})
}
