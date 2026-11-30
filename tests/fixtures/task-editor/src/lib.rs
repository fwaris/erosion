mod model;
mod settings;

use erosion_ui::{runtime::Application, HostEvent, Screen};
use model::Model;
use serde_json::Value;
use std::path::PathBuf;

pub fn open(directory: PathBuf, snapshot: Option<Value>) -> Result<Box<dyn Application>, String> {
    let session = snapshot
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    Ok(Box::new(Model::open(directory, session)?))
}

impl Application for Model {
    fn navigation(&self) -> erosion_ui::runtime::Navigation {
        self.navigation_state()
    }
    fn update(&mut self, event: HostEvent) {
        self.event(event)
    }
    fn screen(&self) -> Screen {
        self.view()
    }
    fn snapshot(&self) -> Value {
        serde_json::to_value(Model::snapshot(self)).unwrap()
    }
}
