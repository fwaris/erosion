use erosion_ui::design::{CanvasPath, Draw};
use serde_json::json;

#[test]
fn path_geometry_and_paint_round_trip_through_the_native_protocol() {
    let outline = CanvasPath::new(1., 2.)
        .quad_to(3., 4., 5., 6.)
        .cubic_to(7., 8., 9., 10., 11., 12.)
        .line_to(13., 14.)
        .close()
        .move_to(15., 16.);
    let geometry = json!([
        {"op":"move", "x":1.0, "y":2.0},
        {"op":"quad", "cx":3.0, "cy":4.0, "x":5.0, "y":6.0},
        {"op":"cubic", "cx1":7.0, "cy1":8.0, "cx2":9.0, "cy2":10.0, "x":11.0, "y":12.0},
        {"op":"line", "x":13.0, "y":14.0},
        {"op":"close"},
        {"op":"move", "x":15.0, "y":16.0}
    ]);
    for (shape, mode) in [
        (outline.clone().fill("#123456"), "fill"),
        (outline.stroke("#123456", 2.), "stroke"),
    ] {
        let wire = serde_json::to_value(&shape).unwrap();
        assert_eq!(wire["shape"], "path");
        assert_eq!(wire["path"], geometry);
        assert_eq!(wire["paint"], mode);
        assert_eq!(wire["color"], "#123456");
        assert_eq!(
            wire["width"],
            if mode == "stroke" {
                json!(2.0)
            } else {
                json!(null)
            }
        );
        assert!(serde_json::from_value::<Draw>(wire).unwrap() == shape);
    }
}
