# Drawing Plotters charts in an Erosion app

Add `erosion-charts` from the same Git revision as your app’s `erosion-ui` dependency. Apps that only use Erosion controls can omit it. Import Plotters from `erosion_charts::plotters` so the chart builder, series and backend agree on their types.

```rust
use erosion_charts::{plotters::prelude::*, render_chart, ChartError};
use erosion_ui::declarative::{Canvas, ViewNode};
use erosion_ui::widgets::ViewModifiers;

fn temperature<M>() -> Result<ViewNode<M, Canvas>, ChartError> {
    let (drawing, ()) = render_chart(320, 160, |area| {
        area.fill(&WHITE)?;
        let mut chart = ChartBuilder::on(area)
            .margin(8).x_label_area_size(28).y_label_area_size(38)
            .build_cartesian_2d(0..4, 10..24)?;
        chart.configure_mesh().x_desc("Hour").y_desc("°C").draw()?;
        chart.draw_series(LineSeries::new(
            [(0, 14), (1, 16), (2, 19), (3, 18), (4, 16)],
            BLUE.stroke_width(3),
        ))?;
        Ok(())
    })?;
    Ok(drawing.canvas("temperature", "Temperature peaked at 19 °C in hour two").height(160))
}
```

The drawing closure receives a real Plotters `DrawingArea`. Put the same `ChartBuilder`, formatter, legend, panel layout or custom element there that you would use with another Plotters backend. Drawing coordinates and pointer coordinates are both in canvas document units. Use a stable control key and return any hit-test geometry from the closure alongside the drawing. Live Monitor uses the projected x positions and sample IDs from the mounted chart, so a new quote cannot silently shift the identity of a tap. Handle a drawing error in the view by showing a native text fallback. [Live Monitor](../samples/gallery/src/monitor/history.rs)

## Styles, fonts and images

Plotters sets stroke widths, colors, opacity, text size, family, style, anchors and quarter-turn rotations. Android and iOS draw labels with native fonts. Generic serif, sans-serif and monospace names map to platform families. A missing named face falls back to a platform face. Plotters measures labels before the native host renders them. Its default lightweight font estimator approximates their bounds, so leave room for long labels and check both platforms. A Rust-registered font used for measurement must also be available to the native host for matching glyphs. Use native Erosion text for accessible descriptions, selected values and system-scaled readings.

Vector shapes remain native drawing operations. A Plotters RGB bitmap element becomes one PNG-backed image on the Erosion canvas. Gallery’s terrain example uses this for an elevation scale. The area example combines a translucent fill, a comparison line and a legend. [Gallery page](../samples/gallery/src/static_charts.rs) · [All 14 Plotters examples](../samples/gallery/src/static_charts/examples.rs)

## Features and custom elements

This crate enables Plotters’ built-in series and chart elements, plus its bitmap backend for RGB elements. Apps can add a direct dependency on the same compatible Plotters version with additional Cargo features. For example, enable `chrono` for date coordinates or `svg_backend` to export a separate SVG file. Each export uses its own backend. Erosion draws the on-screen chart with `CanvasBackend`.

Use the `erosion_charts::backend` re-export for the low-level Plotters backend types when implementing a custom element. For direct access, construct `CanvasBackend::new((width, height), &mut shapes)` and call `into_drawing_area()`. The dual-axis example draws an app-defined element against secondary coordinates and runs as an ordinary Cargo example. [Dual-axis consumer](examples/dual_axis.rs)

```sh
cargo run --locked -p erosion-charts --example dual_axis
```

## Migrating the experimental wrappers

Replace `category_chart`, `numeric_chart`, `pie_chart`, `donut_chart` and `surface_chart` calls with `render_chart` and the corresponding Plotters series or element. Use `Pie::donut_hole` for a donut, `Histogram::horizontal` for a horizontal bar chart and `set_secondary_coord` when series use different units. Replace `LinePlot::with_axes` with a Cartesian chart and `configure_mesh`. Return the plot bounds and projected sample positions if the app handles taps. Each sample now owns its captions, colors, data and selection rules.
