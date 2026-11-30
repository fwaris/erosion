//! Page layout for the Static charts exhibit.
mod examples;

use super::Msg;
use erosion_ui::{declarative::*, design::Role, view, widgets::ViewModifiers};

pub(super) fn view() -> ViewScreen<Msg> {
    view! { screen("Static charts") {
        scroll("weekly-weather").flexible() {
            text("weather-intro", "A week of sample weather", Role::Secondary);
            examples::temperature_line();
            examples::rainfall_columns();
            examples::wind_bars();
            examples::sky_pie();
            examples::sky_donut();
            examples::rainfall_area();
            examples::gust_scatter();
            examples::dashed_forecast();
            examples::dotted_forecast();
            examples::gust_histogram();
            examples::temperature_candles();
            examples::forecast_intervals();
            examples::temperature_boxes();
            examples::terrain_surface();
        }
    }}
}
