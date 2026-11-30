//! Ask the platform picker for one display name.
use erosion_ui::{
    capabilities::{Operation, Outcome},
    runtime::Effect,
};
use std::fmt;

pub fn operation() -> Operation {
    Operation::Plugin {
        library: "dev.erosion.contacts".into(),
        method: "pick".into(),
        payload: serde_json::Value::Null,
    }
}

pub fn pick_contact(request_id: u64) -> Effect {
    Effect::Capability {
        id: request_id,
        request: operation(),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PickError {
    Canceled,
    Unavailable,
    Busy,
    Failed,
}

impl fmt::Display for PickError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Canceled => "Selection canceled.",
            Self::Unavailable => "Contact picker unavailable.",
            Self::Busy => "Another picker is open.",
            Self::Failed => "Could not read the selected contact.",
        })
    }
}

pub fn result(outcome: Outcome) -> Result<String, PickError> {
    match outcome {
        Outcome::Plugin { payload } => payload
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .ok_or(PickError::Failed),
        Outcome::Canceled => Err(PickError::Canceled),
        Outcome::Unavailable => Err(PickError::Unavailable),
        Outcome::Busy => Err(PickError::Busy),
        _ => Err(PickError::Failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_only_a_nonempty_display_name() {
        assert_eq!(
            result(Outcome::Plugin {
                payload: "Ada".into()
            }),
            Ok("Ada".into())
        );
        for bad in [serde_json::Value::Null, "".into(), " ".into(), 12.into()] {
            assert_eq!(
                result(Outcome::Plugin { payload: bad }),
                Err(PickError::Failed)
            );
        }
        assert_eq!(result(Outcome::Canceled), Err(PickError::Canceled));
        assert_eq!(result(Outcome::Unavailable), Err(PickError::Unavailable));
    }
}
