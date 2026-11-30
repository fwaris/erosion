//! Observe battery charge through the native OS. Register this crate in the app plugin list.
//!
//! A location callback cannot receive battery readings.
//! ```compile_fail
//! use erosion_battery_monitor::WatchBattery;
//! use erosion_ui::{commands::{Commands, StreamEvent}, capabilities::Fix};
//! let mut commands = Commands::<()>::default();
//! commands.subscribe(WatchBattery, |_: StreamEvent<Fix, String>| ());
//! ```
use erosion_ui::commands::{NativeSubscription, Policy, Source};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct BatteryReading {
    pub percent: Option<u8>,
    pub charging: Option<bool>,
}

pub struct WatchBattery;
impl NativeSubscription for WatchBattery {
    type Item = BatteryReading;
    type Error = String;
    const POLICY: Policy = Policy::Latest;
    fn decode_item(payload: serde_json::Value) -> serde_json::Result<BatteryReading> {
        let reading: BatteryReading = serde_json::from_value(payload)?;
        if reading.percent.is_some_and(|level| level > 100) {
            return Err(serde::de::Error::custom("charge exceeds 100 percent"));
        }
        Ok(reading)
    }
    fn source(self) -> Source {
        Source {
            library: "dev.erosion.battery",
            method: "watch",
            payload: serde_json::Value::Null,
        }
    }
}
