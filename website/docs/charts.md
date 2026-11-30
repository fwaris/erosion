# Charts with Plotters

In Controls Gallery, **Static charts** draws a week of weather from fixed data. **Live monitor** uses the same canvas to display prices arriving from a background worker. Both use the optional `erosion-charts` crate. Plotters sets up the axes and draws each series, Erosion renders the canvas on the phone, and the app decides what the values mean.

<div class="gallery-exhibits">
  <figure><a href="assets/gallery-chart-area.png"><img src="assets/gallery-chart-area.png" loading="lazy" alt="Rainfall area chart with a translucent fill and a comparison line"></a><figcaption>Static charts on iOS</figcaption></figure>
  <figure><a href="assets/gallery-chart-live.png"><img src="assets/gallery-chart-live.png" loading="lazy" alt="ALDR price history and quote selection controls"></a><figcaption>Live monitor on Android</figcaption></figure>
</div>

## Draw your first series

Add this entry under `[dependencies]` in an app created with the [getting started guide](getting-started.md). If your app uses another revision that includes the adapter, use its existing `erosion-ui` revision for both crates.

```toml
erosion-charts = { git = "https://github.com/fwaris/erosion.git", rev = "70df9f0309dccb398dd5dd0649046d833c60855a" }
```

This view plots five temperature readings. The closure receives a Plotters drawing area, so ordinary Plotters builders control the margins, mesh and line style. On success the function returns a keyed canvas that can be placed alongside native controls. If drawing fails, the caller can show a text explanation in its place.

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

## Choose a chart and style it

The Gallery page lists its examples in screen order. Start there to find a chart, then open its named function in the examples file to see the data, axes and styling together. The 14 examples cover lines, columns, horizontal bars, pie and donut charts, areas, scatter plots, dashed and dotted forecasts, histograms, candlesticks, error bars, box plots and a 3D surface. The rainfall area example combines alpha blending, a comparison series and a legend. [Page layout](https://github.com/fwaris/erosion/blob/main/samples/gallery/src/static_charts.rs) · [Chart examples](https://github.com/fwaris/erosion/blob/main/samples/gallery/src/static_charts/examples.rs)

Canvas text supports font families, styles, anchors and quarter turns. The phone draws the text with available platform fonts. Plotters estimates its size when laying out the axes, so leave space for long labels. Give the canvas a spoken description and show important values as native text so they follow the reader’s text size. For a chart with two units or an app-defined marker, see the [dual-axis example](https://github.com/fwaris/erosion/blob/main/charts/examples/dual_axis.rs).

## Select a point as data arrives

Watch the ten-second [Live Monitor recording from Android](assets/gallery-live-chart.gif). The orange dot marks the latest simulated quote and the time range advances as new readings arrive.

Live monitor returns the projected sample positions from the same drawing closure that renders the line. Taps therefore use the chart’s actual margins and axes. The app keeps the selected sample’s sequence number, so the readout stays on that quote as new ones arrive. Once it leaves the 60-sample history, the readout returns to the latest price. **Previous** and **Next** let a reader explore the same history without aiming at a point. [Monitor chart and hit testing](https://github.com/fwaris/erosion/blob/main/samples/gallery/src/monitor/history.rs)
