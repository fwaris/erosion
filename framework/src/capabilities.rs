//! System-owned file and media operations. Request IDs belong to the app model and survive navigation.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssetRef {
    pub id: String,
    pub name: String,
    pub mime: String,
}

impl AssetRef {
    pub fn image(&self, label: impl Into<String>) -> crate::Control {
        crate::Control::Image {
            label: label.into(),
            asset: format!("private:{}", self.id),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Operation {
    Plugin { library: String, method: String, payload: serde_json::Value },
    Record,
    StopRecording,
    DiscardRecording,
    PlayAudio {
        asset: AssetRef,
    },
    PauseAudio,
    ResumeAudio,
    SeekAudio {
        millis: u64,
    },
    Locate {
        watch: bool,
    },
    Directions {
        point: Coordinate,
    },
    OpenSettings,
    Permission {
        feature: Permission,
    },
    ClipboardRead,
    ClipboardWrite {
        text: String,
    },
    Haptic {
        feedback: Feedback,
    },
    Authenticate,
    /// Verify the device owner with a biometric or the system screen lock.
    VerifyDeviceOwner,
    SecretSet {
        key: String,
        value: String,
        protected: bool,
    },
    SecretGet {
        key: String,
    },
    SecretDelete {
        key: String,
    },
    ImportDocument,
    PickPhoto,
    CapturePhoto,
    Export {
        asset: AssetRef,
    },
    Share {
        text: String,
        assets: Vec<AssetRef>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Stream { event: crate::commands::Frame },
    Plugin { payload: serde_json::Value },
    Recording,
    Playback {
        playing: bool,
        position_ms: u64,
        duration_ms: u64,
    },
    Location {
        fix: Fix,
    },
    Permission {
        granted: bool,
    },
    Text {
        value: String,
    },
    Asset {
        asset: AssetRef,
    },
    Completed,
    Presented,
    Canceled,
    Denied,
    Unavailable,
    SetupRequired,
    Busy,
    Failed,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Location,
    Microphone,
    Camera,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coordinate {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    pub point: Coordinate,
    pub timestamp_ms: u64,
    pub accuracy_m: f64,
    pub reduced: bool,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Feedback {
    Selection,
    Success,
    Warning,
    Firm,
}
