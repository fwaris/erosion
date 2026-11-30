//! A consumer-defined element drawn against a secondary coordinate system.
use erosion_charts::{
    backend::{BackendCoord, DrawingErrorKind},
    plotters::{
        element::{Drawable, PointCollection},
        prelude::*,
    },
    render_chart, ChartError,
};

struct Span((f64, f64), (f64, f64));
impl<'a> PointCollection<'a, (f64, f64)> for &'a Span {
    type Point = (f64, f64);
    type IntoIter = [Self::Point; 2];
    fn point_iter(self) -> Self::IntoIter {
        [self.0, self.1]
    }
}
impl<DB: DrawingBackend> Drawable<DB> for Span {
    fn draw<I: Iterator<Item = BackendCoord>>(
        &self,
        mut points: I,
        db: &mut DB,
        _: (u32, u32),
    ) -> Result<(), DrawingErrorKind<DB::ErrorType>> {
        if let (Some(start), Some(end)) = (points.next(), points.next()) {
            db.draw_line(start, end, &RED.stroke_width(2))?;
            db.draw_circle(end, 3, &RED, true)?;
        }
        Ok(())
    }
}

fn main() -> Result<(), ChartError> {
    let (drawing, marker) = render_chart(320, 180, |root| {
        let mut chart = ChartBuilder::on(root)
            .margin(8)
            .x_label_area_size(24)
            .y_label_area_size(32)
            .right_y_label_area_size(32)
            .build_cartesian_2d(0..10, 0..20)?
            .set_secondary_coord(0.0..1.0, 0.0..100.0);
        chart.configure_mesh().draw()?;
        chart.configure_secondary_axes().y_desc("%").draw()?;
        chart.draw_series(LineSeries::new([(0, 1), (5, 16), (10, 12)], BLUE))?;
        chart.draw_secondary_series([Span((0.1, 25.), (0.8, 75.))])?;
        Ok(chart.secondary_plotting_area().map_coordinate(&(0.8, 75.)))
    })?;
    assert!(marker.0 > 0 && marker.1 > 0);
    let _control = drawing.canvas::<()>("temperature", "Temperature and humidity");
    Ok(())
}
