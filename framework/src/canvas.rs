use crate::design::Draw;
use serde::Serialize;

#[derive(Serialize, PartialEq)]
pub struct Canvas {
    pub label: String,
    pub width: u16,
    pub height: u16,
    pub ink: bool,
    pub shapes: Vec<Draw>,
}
