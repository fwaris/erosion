use super::Msg;
use erosion_charts::{plotters::prelude::*, render_chart, ChartDrawing, ChartError};
use erosion_ui::widgets::ViewModifiers;
use erosion_ui::{
    declarative::*,
    design::{Point, PointerPhase, Role},
    view,
};
use std::{cell::RefCell, collections::VecDeque, ops::Range};

const CAPACITY: usize = 60;
const WIDTH: u16 = 320;
const HEIGHT: u16 = 152;

#[derive(Clone)]
pub(crate) enum Action {
    Touch(PointerPhase, Vec<Point>),
    Previous,
    Next,
}

struct Sample {
    sequence: u64,
    cents: i32,
    timestamp: u64,
}

fn price(cents: i64) -> String {
    format!("${:.2}", cents as f64 / 100.)
}
fn clock(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    )
}

struct HitMap {
    x: Range<i32>,
    y: Range<i32>,
    samples: Vec<(i32, u64)>,
}
impl HitMap {
    fn nearest(&self, point: Point) -> Option<u64> {
        if !(self.x.start as f32..self.x.end as f32).contains(&point.x)
            || !(self.y.start as f32..self.y.end as f32).contains(&point.y)
        {
            return None;
        }
        self.samples
            .iter()
            .min_by(|a, b| {
                (a.0 as f32 - point.x)
                    .abs()
                    .total_cmp(&(b.0 as f32 - point.x).abs())
            })
            .map(|p| p.1)
    }
}

#[derive(Default)]
pub(crate) struct History {
    samples: VecDeque<Sample>,
    selected: Option<u64>,
    mounted_hits: RefCell<Option<HitMap>>,
}

impl History {
    pub(super) fn push(&mut self, sequence: u64, cents: i32, timestamp: u64) {
        if self.samples.len() == CAPACITY {
            let oldest = self.samples.pop_front().unwrap();
            if self.selected == Some(oldest.sequence) {
                self.selected = None;
            }
        }
        self.samples.push_back(Sample {
            sequence,
            cents,
            timestamp,
        });
    }
    fn index(&self) -> Option<usize> {
        self.selected
            .and_then(|id| self.samples.iter().position(|s| s.sequence == id))
            .or_else(|| self.samples.len().checked_sub(1))
    }
    fn plot(&self, low: i64, high: i64) -> Result<(ChartDrawing, HitMap), ChartError> {
        render_chart(WIDTH, HEIGHT, |area| {
            area.fill(&RGBColor(246, 249, 250))?;
            let last = self.samples.len() - 1;
            let xr = if last == 0 { -1..1 } else { 0..last as i32 };
            let mut chart = ChartBuilder::on(area)
                .margin_top(9)
                .margin_right(27)
                .margin_left(2)
                .x_label_area_size(24)
                .y_label_area_size(45)
                .build_cartesian_2d(xr, low..high)?;
            chart
                .configure_mesh()
                .max_light_lines(1)
                .x_labels(3)
                .y_labels(4)
                .x_label_formatter(&|x| {
                    self.samples
                        .get(*x as usize)
                        .map(|s| clock(s.timestamp))
                        .unwrap_or_default()
                })
                .y_label_formatter(&|v| price(*v))
                .label_style(("sans-serif", 11))
                .draw()?;
            let coords = self
                .samples
                .iter()
                .enumerate()
                .map(|(i, s)| (i as i32, i64::from(s.cents)));
            chart.draw_series(LineSeries::new(
                coords.clone(),
                RGBColor(0, 147, 150).stroke_width(3),
            ))?;
            if let Some(i) = self.index() {
                chart.draw_series(std::iter::once(Circle::new(
                    (i as i32, i64::from(self.samples[i].cents)),
                    3,
                    RGBColor(198, 106, 24).filled(),
                )))?;
            }
            let plot = chart.plotting_area();
            let (x, y) = plot.get_pixel_range();
            let samples = coords
                .zip(&self.samples)
                .map(|(p, s)| (plot.map_coordinate(&p).0, s.sequence))
                .collect();
            Ok(HitMap { x, y, samples })
        })
    }
    pub(crate) fn select(&mut self, action: Action) {
        let Some(i) = self.index() else { return };
        let index = match action {
            Action::Touch(PointerPhase::End, points) => {
                let id = points
                    .last()
                    .and_then(|p| self.mounted_hits.borrow().as_ref()?.nearest(*p));
                id.and_then(|id| self.samples.iter().position(|s| s.sequence == id))
            }
            Action::Touch(..) => None,
            Action::Previous => i.checked_sub(1),
            Action::Next => (i + 1 < self.samples.len()).then_some(i + 1),
        };
        if let Some(index) = index {
            self.selected = Some(self.samples[index].sequence);
        }
    }
    pub(super) fn view(&self) -> Fragment<Msg> {
        let limits = self
            .samples
            .iter()
            .map(|s| i64::from(s.cents))
            .fold(None, |limits, v| {
                let (low, high) = limits.unwrap_or((v, v));
                Some((low.min(v), high.max(v)))
            })
            .map(|(low, high)| {
                if low == high {
                    (low - 1, high + 1)
                } else {
                    (low, high)
                }
            });
        self.mounted_hits.replace(None);
        let index = self.index();
        view! { fragment() {
            text("chart-title", "ALDR price history", Role::Title);
            if let Some((low, high)) = limits {
                let range = format!("Price range  {} – {}", price(low), price(high));
                text("price-range", range, Role::Secondary);
                match self.plot(low,high) {
                    Ok((drawing,hits)) => {
                        let _ = self.mounted_hits.replace(Some(hits));
                        drawing.canvas("aldr-chart","ALDR price history. Use Previous and Next to explore samples.").height(HEIGHT)
                            .on_pointer_endpoints(|phase,points|Msg::Chart(Action::Touch(phase,points)));
                    }
                    Err(error) => { text("plot-error",format!("Chart unavailable: {error}"),Role::Body); }
                }
                let start = clock(self.samples.front().unwrap().timestamp);
                let end = clock(self.samples.back().unwrap().timestamp);
                text("time-range", format!("{start} – {end} UTC"), Role::Secondary);
            }
            if let Some(i) = index {
                let sample = &self.samples[i];
                let label = if self.selected.is_some() { "Selected" } else { "Latest" };
                let value = format!("{label}  {} at {} UTC", price(sample.cents.into()), clock(sample.timestamp));
                text("chart-value", value, Role::Body);
                flow("chart-actions", 8) {
                    button("previous-sample", "Previous").enabled(i > 0).on_press(Msg::Chart(Action::Previous));
                    button("next-sample", "Next").enabled(i + 1 < self.samples.len()).on_press(Msg::Chart(Action::Next));
                }
            } else {
                text("chart-empty", "Waiting for the first ALDR quote…", Role::Secondary);
            }
        }}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn taps_use_the_mounted_plot_gutters_and_sample_ids() {
        let mut history = History::default();
        for id in 1..=3 {
            history.push(id, 4000 + id as i32, id);
        }
        let _ = history.view();
        let hits = history.mounted_hits.borrow();
        let hits = hits.as_ref().unwrap();
        let inside = Point {
            x: hits.samples[1].0 as f32,
            y: hits.y.start as f32 + 1.,
        };
        assert_eq!(hits.nearest(inside), Some(2));
        assert_eq!(
            hits.nearest(Point {
                x: (hits.x.start - 1) as f32,
                ..inside
            }),
            None
        );
        assert_eq!(
            hits.nearest(Point {
                y: hits.y.end as f32,
                ..inside
            }),
            None
        );
    }

    #[test]
    fn selection_survives_live_updates_until_eviction() {
        let mut h = History::default();
        for id in 1..=60 {
            h.push(id, id as i32, id);
        }
        h.select(Action::Previous);
        assert_eq!(h.selected, Some(59));
        h.push(61, 50, 61);
        assert_eq!(h.samples[h.index().unwrap()].sequence, 59);
        h.select(Action::Next);
        assert_eq!(h.selected, Some(60));
        for id in 62..=120 {
            h.push(id, 0, id);
        }
        assert_eq!(h.selected, None);
        assert_eq!(h.samples[h.index().unwrap()].sequence, 120);
    }
}
