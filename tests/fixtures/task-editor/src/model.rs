use erosion_ui::{Control::*, HostEvent, Item, Screen};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    time::Duration,
};
use tempfile::NamedTempFile;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u32,
    pub title: String,
    pub done: bool,
    pub date: String,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Session {
    pub filter: String,
    draft: Option<Task>,
    settings: bool,
    inject: bool,
    #[serde(default, alias = "serial")]
    draft_generation: u64,
    ticks: u32,
    message: String,
    #[serde(default)]
    validation_error: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    List,
    Editor,
    Settings,
}

pub struct Model {
    nav: erosion_ui::runtime::Routes<Page>,
    tasks: Vec<Task>,
    session: Session,
    directory: PathBuf,
    pending: Option<(u64, Receiver<Result<Task, String>>)>,
}

fn write_task(directory: &Path, task: &Task) -> Result<(), String> {
    let mut tmp = NamedTempFile::new_in(directory).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut tmp, task).map_err(|e| e.to_string())?;
    tmp.as_file().sync_all().map_err(|e| e.to_string())?;
    tmp.persist(directory.join(format!("{}.json", task.id)))
        .map_err(|e| e.to_string())?;
    Ok(())
}

impl Model {
    pub fn open(directory: PathBuf, mut session: Session) -> Result<Self, String> {
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let mut tasks: Vec<Task> = (1..=1000)
            .map(|id| Task {
                id,
                title: format!("Task {id:04}"),
                done: false,
                date: "2026-01-01".into(),
            })
            .collect();
        for entry in fs::read_dir(&directory).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().and_then(|v| v.to_str()) != Some("json") {
                continue;
            }
            let task: Task =
                serde_json::from_reader(fs::File::open(&path).map_err(|e| e.to_string())?)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            let index = task
                .id
                .checked_sub(1)
                .and_then(|i| tasks.get_mut(i as usize))
                .ok_or("invalid stored task ID")?;
            *index = task;
        }
        if session.message == "Saving…" {
            session.message = "Review the restored draft".into();
        }
        let mut nav = erosion_ui::runtime::Routes::new(Page::List);
        if session.draft.is_some() {
            nav.push(Page::Editor);
        } else if session.settings {
            nav.push(Page::Settings);
        }
        Ok(Self {
            nav,
            tasks,
            session,
            directory,
            pending: None,
        })
    }

    pub fn snapshot(&self) -> &Session {
        &self.session
    }

    fn push(&mut self, page: Page) {
        self.nav.push(page);
        self.session.draft_generation += 1;
        self.session.validation_error = false;
        self.session.message.clear();
        self.session.ticks = 0;
    }

    fn back(&mut self) {
        self.nav.pop();
        self.session.settings = false;
        self.session.draft = None;
        self.session.validation_error = false;
        self.session.message.clear();
    }

    fn save(&mut self) {
        let Some(task) = self.session.draft.clone() else {
            return;
        };
        if self.pending.is_some() {
            return;
        }
        if task.title.trim().is_empty() {
            self.session.validation_error = true;
            self.session.message = "Enter a title".into();
            return;
        }
        let (send, receive) = mpsc::channel();
        let directory = self.directory.clone();
        let inject = self.session.inject;
        self.session.inject = false;
        self.session.validation_error = false;
        self.session.message = "Saving…".into();
        self.pending = Some((self.session.draft_generation, receive));
        std::thread::spawn(move || {
            // A fixed delay makes navigation during a save reproducible.
            std::thread::sleep(Duration::from_millis(250));
            let result = if inject {
                Err(io::Error::other("Injected save failure").to_string())
            } else {
                write_task(&directory, &task).map(|_| task)
            };
            let _ = send.send(result);
        });
    }

    fn poll(&mut self) {
        let Some((generation, receiver)) = self.pending.as_ref() else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("Save worker disconnected".into()),
        };
        let current =
            self.nav.current_page() == Page::Editor && *generation == self.session.draft_generation;
        self.pending = None;
        match result {
            Ok(task) => {
                let i = (task.id - 1) as usize;
                let unchanged = self.session.draft.as_ref() == Some(&task);
                self.tasks[i] = task;
                if current && unchanged {
                    self.back()
                } else if current {
                    self.session.message = "Earlier edit saved".into()
                }
            }
            Err(e) if current => self.session.message = e,
            Err(_) => {}
        }
    }

    pub fn event(&mut self, event: HostEvent) {
        match event {
            HostEvent::Back => self.back(),
            HostEvent::Poll => self.poll(),
            HostEvent::Pick { key, id }
                if key == "tasks" && self.nav.current_page() == Page::List =>
            {
                if let Some(task) = self.tasks.iter().find(|t| t.id == id).cloned() {
                    self.push(Page::Editor);
                    self.session.draft = Some(task);
                }
            }
            HostEvent::Input { key, value }
                if key == "filter" && self.nav.current_page() == Page::List =>
            {
                self.session.filter = value
            }
            HostEvent::Input { key, value } => {
                if let Some(task) = self.session.draft.as_mut() {
                    match key.as_str() {
                        "title" => {
                            if self.session.validation_error && !value.trim().is_empty() {
                                self.session.validation_error = false;
                                self.session.message.clear();
                            }
                            task.title = value;
                        }
                        "date" => task.date = value,
                        _ => {}
                    }
                }
            }
            HostEvent::Toggle { key, checked } if key == "fail" && self.session.settings => {
                self.session.inject = checked
            }
            HostEvent::Toggle { key, checked } if key == "done" => {
                if let Some(t) = self.session.draft.as_mut() {
                    t.done = checked
                }
            }
            HostEvent::Press { key } => match key.as_str() {
                "settings" if self.nav.current_page() == Page::List => {
                    self.push(Page::Settings);
                    self.session.settings = true
                }
                "tick" => self.session.ticks += 1,
                "save" => self.save(),
                "close" => self.back(),
                _ => {}
            },
            _ => {}
        }
    }

    pub fn view(&self) -> Screen {
        let s = &self.session;
        let busy = self.pending.is_some();
        let (name, children) = if let Some(t) = &s.draft {
            (
                "Edit task",
                vec![
                    Field {
                        label: "Title".into(),
                        value: t.title.clone(),
                    }
                    .key("title"),
                    Switch {
                        label: "Completed".into(),
                        checked: t.done,
                    }
                    .key("done"),
                    Date {
                        label: "Due date".into(),
                        value: t.date.clone(),
                    }
                    .key("date"),
                    Row {
                        children: vec![
                            Button {
                                icon: None,
                                label: "Update counter".into(),
                                enabled: true,
                            }
                            .key("tick"),
                            Text {
                                error_style: false,
                                label: s.ticks.to_string(),
                            }
                            .key("count"),
                        ],
                    }
                    .key("counter"),
                    message_style(s.validation_error).label("message", s.message.clone()),
                    Button {
                        icon: None,
                        label: "Save".into(),
                        enabled: !busy,
                    }
                    .key("save"),
                ],
            )
        } else if s.settings {
            ("Study settings", crate::settings::form(s.inject))
        } else {
            let query = s.filter.to_lowercase();
            let items = self
                .tasks
                .iter()
                .filter(|t| t.title.to_lowercase().contains(&query))
                .map(|t| Item {
                    id: t.id,
                    label: if t.done {
                        format!("✓ {}", t.title)
                    } else {
                        t.title.clone()
                    },
                })
                .collect();
            (
                "Tasks",
                vec![
                    Field {
                        label: "Filter tasks".into(),
                        value: s.filter.clone(),
                    }
                    .key("filter"),
                    Button {
                        icon: None,
                        label: "Study settings".into(),
                        enabled: true,
                    }
                    .key("settings"),
                    List { items }.key("tasks"),
                ],
            )
        };
        Screen {
            toolbar: Vec::new(),

            title: name.into(),
            root: Column { children }.key("root"),
            busy,
        }
    }
}
impl Model {
    pub fn navigation_state(&self) -> erosion_ui::runtime::Navigation {
        self.nav.navigation()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::time::{Duration, Instant};
    use tempfile::tempdir;

    fn dispatch(m: &mut Model, e: Value) {
        m.event(serde_json::from_value(e).unwrap())
    }
    fn pick(m: &mut Model, id: u32) {
        dispatch(m, json!({"kind":"pick","key":"tasks","id":id}))
    }
    fn press(m: &mut Model, k: &str) {
        dispatch(m, json!({"kind":"press","key":k}))
    }
    fn input(m: &mut Model, k: &str, v: &str) {
        dispatch(m, json!({"kind":"input","key":k,"value":v}))
    }
    fn settle(m: &mut Model) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while m.pending.is_some() {
            assert!(Instant::now() < deadline);
            m.event(HostEvent::Poll);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn filter_preserves_ids_and_editing_survives_other_updates() {
        let dir = tempdir().unwrap();
        let mut m = Model::open(dir.path().into(), Session::default()).unwrap();
        assert_eq!(m.tasks.len(), 1000);
        input(&mut m, "filter", "099");
        let tree = serde_json::to_value(m.view()).unwrap();
        let items = tree
            .pointer("/root/children/2/items")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(items.len(), 11);
        assert_eq!(items[0]["id"], 99);
        pick(&mut m, 99);
        input(&mut m, "title", "にほん🌱");
        let generation = m.session.draft_generation;
        press(&mut m, "tick");
        assert_eq!(m.session.draft_generation, generation);
        assert_eq!(m.session.draft.as_ref().unwrap().title, "にほん🌱");
        assert_eq!(m.session.ticks, 1);
        input(&mut m, "title", " ");
        press(&mut m, "save");
        assert!(m.pending.is_none());
        assert_eq!(m.session.message, "Enter a title");
    }

    #[test]
    fn injected_failure_can_retry_and_persist_date_title_and_switch() {
        let dir = tempdir().unwrap();
        let mut m = Model::open(dir.path().into(), Session::default()).unwrap();
        press(&mut m, "settings");
        dispatch(&mut m, json!({"kind":"toggle","key":"fail","checked":true}));
        press(&mut m, "close");
        pick(&mut m, 1);
        input(&mut m, "title", "Edited");
        input(&mut m, "date", "2027-02-01");
        dispatch(&mut m, json!({"kind":"toggle","key":"done","checked":true}));
        press(&mut m, "save");
        settle(&mut m);
        assert_eq!(m.session.message, "Injected save failure");
        assert!(m.session.draft.is_some());
        press(&mut m, "save");
        settle(&mut m);
        assert!(m.nav.current_page() == Page::List);
        let restored = Model::open(dir.path().into(), Session::default()).unwrap();
        assert_eq!(restored.tasks[0].title, "Edited");
        assert!(restored.tasks[0].done);
        assert_eq!(restored.tasks[0].date, "2027-02-01");
    }

    #[test]
    fn reopening_during_save_does_not_replace_the_new_draft() {
        let dir = tempdir().unwrap();
        let mut m = Model::open(dir.path().into(), Session::default()).unwrap();
        pick(&mut m, 2);
        input(&mut m, "title", "First");
        press(&mut m, "save");
        m.event(HostEvent::Back);
        pick(&mut m, 2);
        input(&mut m, "title", "Second");
        let generation = m.session.draft_generation;
        settle(&mut m);
        assert_eq!(m.tasks[1].title, "First");
        assert_eq!(m.session.draft_generation, generation);
        assert_eq!(m.session.draft.as_ref().unwrap().title, "Second");
    }

    #[test]
    fn restores_a_draft_from_a_snapshot_with_legacy_route_numbers() {
        let session = serde_json::from_value(json!({
            "filter":"99", "draft":{"id":99,"title":"Unsent","done":false,"date":"2026-01-01"},
            "settings":false,"inject":false,"route":12,"serial":14,"ticks":0,"message":""
        }))
        .unwrap();
        let dir = tempdir().unwrap();
        let mut model = Model::open(dir.path().into(), session).unwrap();
        assert!(model.nav.current_page() == Page::Editor);
        assert_eq!(model.session.draft.as_ref().unwrap().title, "Unsent");
        model.back();
        assert_eq!(model.session.filter, "99");
    }

    #[test]
    fn in_flight_edit_and_process_snapshot_survive() {
        let dir = tempdir().unwrap();
        let mut m = Model::open(dir.path().into(), Session::default()).unwrap();
        pick(&mut m, 3);
        input(&mut m, "title", "Saved");
        press(&mut m, "save");
        input(&mut m, "title", "Later");
        let snapshot = serde_json::to_value(m.snapshot()).unwrap();
        settle(&mut m);
        assert_eq!(m.session.draft.as_ref().unwrap().title, "Later");
        let again =
            Model::open(dir.path().into(), serde_json::from_value(snapshot).unwrap()).unwrap();
        assert_eq!(again.tasks[2].title, "Saved");
        assert_eq!(again.session.draft.unwrap().title, "Later");
        assert!(again.pending.is_none());
    }
}

fn message_style(error: bool) -> erosion_ui::TextStyle {
    erosion_ui::TextStyle { error }
}
