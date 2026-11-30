//! A section filter, an editor draft, and saved tasks have different lifetimes.
use erosion_ui::{declarative::*, design::Role, view, widgets::ViewModifiers};

struct Project {
    name: &'static str,
    task: String,
}

/// These records live in the Gallery for the duration of this app session.
pub(super) struct Records(Vec<Project>);

impl Default for Records {
    fn default() -> Self {
        Self(vec![
            Project {
                name: "Community garden",
                task: "Plant the seedlings".into(),
            },
            Project {
                name: "Walking club",
                task: "Choose a route".into(),
            },
        ])
    }
}

pub(super) enum Page {
    List { filter: String },
    Detail(usize),
    Editor { project: usize, draft: String },
}

impl Page {
    pub(super) fn list() -> Self {
        Self::List {
            filter: String::new(),
        }
    }
}

#[derive(Clone)]
pub(super) enum Msg {
    Filter(String),
    Open(usize),
    Edit,
    Draft(String),
    Save,
    Back,
}

pub(super) enum Navigation {
    Stay,
    Back,
    Push(Page),
}

pub(super) fn update(page: &mut Page, records: &mut Records, msg: Msg) -> Navigation {
    match (page, msg) {
        (_, Msg::Back) => return Navigation::Back,
        (Page::List { filter }, Msg::Filter(value)) => *filter = value,
        (Page::List { .. }, Msg::Open(id)) if id < records.0.len() => {
            return Navigation::Push(Page::Detail(id));
        }
        (Page::Detail(id), Msg::Edit) => {
            return Navigation::Push(Page::Editor {
                project: *id,
                draft: records.0[*id].task.clone(),
            });
        }
        (Page::Editor { draft, .. }, Msg::Draft(value)) => *draft = value,
        (Page::Editor { project, draft }, Msg::Save) if !draft.trim().is_empty() => {
            records.0[*project].task = draft.trim().to_owned();
            return Navigation::Back;
        }
        _ => {}
    }
    Navigation::Stay
}

pub(super) fn view(page: &Page, records: &Records) -> ViewScreen<Msg> {
    match page {
        Page::List { filter } => {
            let query = filter.trim().to_lowercase();
            view! { screen("Projects") {
                field("project-filter", "Filter projects", filter).on_input(Msg::Filter);
                scroll("project-list").flexible() {
                    for (id, project) in records.0.iter().enumerate() {
                        if project.name.to_lowercase().contains(&query) {
                            button(&format!("project-{id}"), project.name).on_press(Msg::Open(id));
                        }
                    }
                }
                button("projects-back", "Back to gallery").on_press(Msg::Back);
            }}
        }
        Page::Detail(id) => {
            let project = &records.0[*id];
            view! { screen(project.name) {
                text("task", &project.task, Role::Title);
                button("edit-task", "Edit task").on_press(Msg::Edit);
                button("projects-back", "Back to projects").on_press(Msg::Back);
            }}
        }
        Page::Editor { draft, .. } => view! { screen("Edit task") {
            field("task-draft", "Task title", draft).on_input(Msg::Draft);
            button("save-task", "Save").enabled(!draft.trim().is_empty()).on_press(Msg::Save);
            button("projects-back", "Discard changes").on_press(Msg::Back);
        }},
    }
}
