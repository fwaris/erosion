use super::Msg;
use erosion_charts::{
    plotters::{coord::types::RangedCoordi32, prelude::*},
    render_chart, CanvasBackend, ChartArea, ChartError,
};
use erosion_ui::{declarative::*, design::Role, view, widgets::ViewModifiers};
use std::ops::Range;

const WIDTH: u16 = 320;
const HEIGHT: u16 = 168;
const TEAL: RGBColor = RGBColor(8, 126, 128);
const ORANGE: RGBColor = RGBColor(184, 82, 39);
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
type Result<T = ()> = std::result::Result<T, ChartError>;
type Axes<'a, 'b> =
    ChartContext<'a, CanvasBackend<'b>, Cartesian2d<RangedCoordi32, RangedCoordi32>>;

fn xy<'a, 'b>(
    area: &'a ChartArea<'b>,
    x: Range<i32>,
    y: Range<i32>,
    x_desc: &str,
    y_desc: &str,
) -> Result<Axes<'a, 'b>> {
    let mut chart = ChartBuilder::on(area)
        .margin(8)
        .x_label_area_size(38)
        .y_label_area_size(40)
        .build_cartesian_2d(x, y)?;
    chart
        .configure_mesh()
        .x_labels(5)
        .y_labels(4)
        .max_light_lines(1)
        .label_style(("sans-serif", 11))
        .axis_desc_style(("sans-serif", 12))
        .x_desc(x_desc)
        .y_desc(y_desc)
        .draw()?;
    Ok(chart)
}

fn example(
    key: &str,
    title: &str,
    readings: impl Into<String>,
    draw: impl FnOnce(&ChartArea<'_>) -> Result,
) -> ViewNode<Msg> {
    let rendered = render_chart(WIDTH, HEIGHT, |area| {
        area.fill(&RGBColor(246, 249, 250))?;
        draw(area)
    });
    view! { column(key) {
        text(&format!("{key}-title"),title,Role::Title);
        match rendered {
            Ok((drawing,())) => { drawing.canvas(&format!("{key}-plot"),title).height(HEIGHT); }
            Err(error) => { text(&format!("{key}-error"),format!("Chart unavailable: {error}"),Role::Body); }
        }
        text(&format!("{key}-readings"),readings.into(),Role::Body);
    }}
}

fn sky(area: &ChartArea<'_>, donut: bool) -> Result {
    let mut pie = Pie::new(
        &(125, 84),
        &61.,
        &[4., 2., 1.],
        &[TEAL, ORANGE, RGBColor(102, 84, 167)],
        &["Clear", "Cloudy", "Rainy"],
    );
    pie.start_angle(-90.);
    pie.label_style(("sans-serif", 13));
    pie.percentages(("sans-serif", 12).into_font().color(&WHITE));
    if donut {
        pie.donut_hole(28.);
    }
    area.draw(&pie)
}

const FORECAST: [(i32, i32); 5] = [(0, 14), (1, 16), (2, 19), (3, 18), (4, 16)];

fn daily_readings(values: &[i32], unit: &str) -> String {
    DAYS.iter()
        .zip(values)
        .map(|(day, value)| format!("{day} {value} {unit}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn temperature_line() -> ViewNode<Msg> {
    let highs = [16, 18, 21, 23, 19, 17, 20];
    example(
        "temperature",
        "Line · Daily high temperature",
        daily_readings(&highs, "°C"),
        |area| {
            let mut chart = ChartBuilder::on(area)
                .margin(10)
                .x_label_area_size(22)
                .y_label_area_size(40)
                .build_cartesian_2d(0..6, 10..25)?;
            chart
                .configure_mesh()
                .x_labels(7)
                .x_label_formatter(&|i| DAYS[*i as usize].into())
                .y_desc("°C")
                .label_style(("sans-serif", 11))
                .draw()?;
            chart.draw_series(LineSeries::new((0..).zip(highs), TEAL.stroke_width(3)))?;
            Ok(())
        },
    )
}

pub(super) fn rainfall_columns() -> ViewNode<Msg> {
    let rain = [0, 2, 8, 4, 0, 0, 3];
    example(
        "rainfall",
        "Column · Daily rainfall",
        daily_readings(&rain, "mm"),
        |area| {
            let mut chart = ChartBuilder::on(area)
                .margin(8)
                .x_label_area_size(22)
                .y_label_area_size(40)
                .build_cartesian_2d((0..7).into_segmented(), 0..10)?;
            chart
                .configure_mesh()
                .x_labels(7)
                .x_label_formatter(&|v| match v {
                    SegmentValue::CenterOf(i) => DAYS.get(*i as usize).unwrap_or(&"").to_string(),
                    _ => String::new(),
                })
                .y_desc("mm")
                .label_style(("sans-serif", 11))
                .draw()?;
            chart.draw_series(
                Histogram::vertical(&chart)
                    .margin(6)
                    .style(TEAL.filled())
                    .data((0..).zip(rain)),
            )?;
            Ok(())
        },
    )
}

pub(super) fn wind_bars() -> ViewNode<Msg> {
    example(
        "wind",
        "Bar · Peak wind by site",
        "Coast 32 km/h, Valley 14 km/h, Ridge 41 km/h",
        |area| {
            let mut chart = ChartBuilder::on(area)
                .margin(8)
                .x_label_area_size(28)
                .y_label_area_size(44)
                .build_cartesian_2d(0..50, (0..3).into_segmented())?;
            chart
                .configure_mesh()
                .y_labels(3)
                .y_label_formatter(&|v| match v {
                    SegmentValue::CenterOf(i) => ["Coast", "Valley", "Ridge"]
                        .get(*i as usize)
                        .unwrap_or(&"")
                        .to_string(),
                    _ => String::new(),
                })
                .x_desc("km/h")
                .draw()?;
            chart.draw_series(
                Histogram::horizontal(&chart)
                    .margin(5)
                    .style(TEAL.filled())
                    .data((0..).zip([32, 14, 41])),
            )?;
            Ok(())
        },
    )
}

pub(super) fn sky_pie() -> ViewNode<Msg> {
    example(
        "conditions",
        "Pie · Days by sky condition",
        "Days: Clear 4, Cloudy 2, Rainy 1",
        |a| sky(a, false),
    )
}

pub(super) fn sky_donut() -> ViewNode<Msg> {
    example(
        "donut",
        "Donut · Days by sky condition",
        "Days: Clear 4, Cloudy 2, Rainy 1",
        |a| sky(a, true),
    )
}

pub(super) fn rainfall_area() -> ViewNode<Msg> {
    example(
        "area",
        "Area · Rain over four hours",
        "Observed rainfall peaks at 7 mm in hour 2. The dashed forecast peaks at 5 mm.",
        |area| {
            let mut c = xy(area, 0..4, 0..8, "Hour", "Rain (mm)")?;
            c.draw_series(
                AreaSeries::new([(0, 0), (1, 3), (2, 7), (3, 2), (4, 0)], 0, TEAL.mix(0.35))
                    .border_style(TEAL),
            )?
            .label("Observed")
            .legend(|(x, y)| {
                Rectangle::new([(x, y - 3), (x + 15, y + 3)], TEAL.mix(0.35).filled())
            });
            c.draw_series(DashedLineSeries::new(
                [(0, 0), (1, 2), (2, 5), (3, 3), (4, 1)],
                5,
                3,
                ORANGE.stroke_width(2),
            ))?
            .label("Forecast")
            .legend(|(x, y)| PathElement::new([(x, y), (x + 15, y)], ORANGE));
            c.configure_series_labels()
                .label_font(("sans-serif", 10))
                .background_style(WHITE.mix(0.85))
                .draw()?;
            Ok(())
        },
    )
}

pub(super) fn gust_scatter() -> ViewNode<Msg> {
    example(
        "scatter",
        "Scatter · Wind and gust speed",
        "Five observations pair wind speed with gust speed in km/h.",
        |area| {
            xy(area, 0..40, 0..60, "Wind (km/h)", "Gust (km/h)")?.draw_series(
                [(10, 18), (17, 26), (16, 35), (28, 46), (35, 54)]
                    .map(|p| Circle::new(p, 4, TEAL.filled())),
            )?;
            Ok(())
        },
    )
}

pub(super) fn dashed_forecast() -> ViewNode<Msg> {
    example(
        "dashed",
        "Dashed line · Temperature forecast",
        "Hours 0–4: 14, 16, 19, 18 and 16 °C.",
        |area| {
            xy(area, 0..4, 10..22, "Hour", "°C")?.draw_series(DashedLineSeries::new(
                FORECAST,
                7,
                4,
                TEAL.stroke_width(2),
            ))?;
            Ok(())
        },
    )
}

pub(super) fn dotted_forecast() -> ViewNode<Msg> {
    example(
        "dotted",
        "Dotted line · Temperature forecast",
        "The same hourly forecast with evenly spaced dots.",
        |area| {
            xy(area, 0..4, 10..22, "Hour", "°C")?.draw_series(DottedLineSeries::new(
                FORECAST,
                0,
                7,
                |p| Circle::new(p, 2, TEAL.filled()),
            ))?;
            Ok(())
        },
    )
}

pub(super) fn gust_histogram() -> ViewNode<Msg> {
    example(
        "histogram",
        "Histogram · Gust frequency",
        "Gust counts by 10 km/h interval: 1, 3, 4 and 1.",
        |area| {
            let mut c = ChartBuilder::on(area)
                .margin(8)
                .x_label_area_size(38)
                .y_label_area_size(38)
                .build_cartesian_2d((0..4).into_segmented(), 0..5)?;
            c.configure_mesh()
                .x_labels(4)
                .x_label_formatter(&|v| match v {
                    SegmentValue::CenterOf(i) => format!("{}–{}", i * 10, i * 10 + 9),
                    _ => String::new(),
                })
                .x_desc("Gust (km/h)")
                .y_desc("Count")
                .label_style(("sans-serif", 11))
                .draw()?;
            c.draw_series(
                Histogram::vertical(&c)
                    .style(TEAL.filled())
                    .margin(1)
                    .data([4, 12, 13, 18, 21, 23, 26, 28, 35].map(|v| (v / 10, 1))),
            )?;
            Ok(())
        },
    )
}

pub(super) fn temperature_candles() -> ViewNode<Msg> {
    example(
        "candles",
        "Candlestick · Temperature by day",
        "Morning to evening readings: 16–19, 19–16 and 16–22 °C.",
        |area| {
            xy(area, 0..4, 10..26, "Day", "°C")?.draw_series(
                [
                    (1, 16, 22, 14, 19),
                    (2, 19, 21, 15, 16),
                    (3, 16, 24, 16, 22),
                ]
                .map(|(x, o, h, l, c)| {
                    CandleStick::new(x, o, h, l, c, TEAL.filled(), ORANGE.filled(), 16)
                }),
            )?;
            Ok(())
        },
    )
}

pub(super) fn forecast_intervals() -> ViewNode<Msg> {
    example(
        "errors",
        "Error bars · Forecast uncertainty",
        "Forecasts: 15, 19 and 17 °C. Intervals: 12–18, 15–23 and 13–21 °C.",
        |area| {
            xy(area, 0..4, 10..26, "Day", "°C")?.draw_series(
                [(1, 12, 15, 18), (2, 15, 19, 23), (3, 13, 17, 21)].map(|(x, l, m, h)| {
                    ErrorBar::new_vertical(x, l, m, h, TEAL.stroke_width(2), 12)
                }),
            )?;
            Ok(())
        },
    )
}

pub(super) fn temperature_boxes() -> ViewNode<Msg> {
    example(
        "boxes",
        "Box plot · Temperature spread",
        "Three groups of five readings with medians of 15, 19 and 17 °C.",
        |area| {
            let mut c = ChartBuilder::on(area)
                .margin(8)
                .x_label_area_size(38)
                .y_label_area_size(50)
                .build_cartesian_2d(0..4, 4f32..32.)?;
            c.configure_mesh().x_desc("Group").y_desc("°C").draw()?;
            c.draw_series(
                (1..)
                    .zip([
                        [13, 14, 15, 16, 17],
                        [15, 17, 19, 20, 21],
                        [14, 16, 17, 18, 20],
                    ])
                    .map(|(i, g)| {
                        Boxplot::new_vertical(i, &Quartiles::new(&g))
                            .width(18)
                            .style(TEAL)
                    }),
            )?;
            Ok(())
        },
    )
}

pub(super) fn terrain_surface() -> ViewNode<Msg> {
    example("surface","3D surface · Terrain elevation","A four-by-four survey grid rises from 10 m to an interior peak of 25 m. The color strip shows the elevation scale.",|area|{
                let terrain=[[10,12,14,13],[12,18,22,16],[11,17,25,18],[10,13,16,12]];
                let mut c=ChartBuilder::on(area).margin(14).margin_bottom(28).build_cartesian_3d(0..3,10..25,0..3)?;
                c.configure_axes().max_light_lines(1).label_style(("sans-serif",10)).draw()?;
                let shade=|v:&i32| RGBColor(30+((*v-10)*6) as u8,96+((*v-10)*7) as u8,140);
                c.draw_series(SurfaceSeries::xoz(0..4,0..4,|x,z|terrain[z as usize][x as usize]).style_func(&|v|shade(v).filled()))?;
                let pixels=(0..6).flat_map(|_|(0..64).flat_map(|i|{let RGBColor(r,g,b)=shade(&(10+i*15/63));[r,g,b]})).collect();
                if let Some(strip)=BitMapElement::with_owned_buffer((244,5),(64,6),pixels){area.draw(&strip)?;}
                Ok(())
            })
}
