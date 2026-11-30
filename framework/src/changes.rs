use crate::{Control, Node, Screen};
use serde::Serialize;

#[derive(Serialize)]
pub struct Change<'a> {
    pub path: Vec<usize>,
    pub key: &'a str,
    #[serde(flatten)]
    pub property: Property<'a>,
}

#[derive(Serialize)]
#[serde(tag = "set", content = "value", rename_all = "snake_case")]
pub enum Property<'a> {
    Label(&'a str),
    FieldValue(&'a str),
    ErrorStyle(bool),
    MapOverlays(Vec<(usize, &'a crate::map::MapOverlay)>),
    Shapes(&'a [crate::design::Draw]),
    Items(&'a [crate::Item]),
}

/// Indices address an already-mounted tree. A different key, kind or child
/// order requires reconciliation from a complete screen before using indices.
pub fn compare<'a>(old: &Screen, next: &'a Screen) -> Option<Vec<Change<'a>>> {
    if old.toolbar != next.toolbar || old.title != next.title || old.busy != next.busy {
        return None;
    }
    let mut changes = Vec::new();
    compare_node(&old.root, &next.root, &mut Vec::new(), &mut changes)?;
    Some(changes)
}

fn compare_node<'a>(
    old: &Node,
    next: &'a Node,
    path: &mut Vec<usize>,
    out: &mut Vec<Change<'a>>,
) -> Option<()> {
    if old.accessibility != next.accessibility || old.key != next.key || old.style != next.style {
        return None;
    }
    let mut emit = |property| {
        out.push(Change {
            path: path.clone(),
            key: &next.key,
            property,
        })
    };
    match (&old.control, &next.control) {
        (Control::Row { children: a }, Control::Row { children: b })
        | (Control::Column { children: a }, Control::Column { children: b })
        | (Control::Overlay { children: a }, Control::Overlay { children: b })
            if a.len() == b.len() =>
        {
            for (i, (prev, current)) in a.iter().zip(b).enumerate() {
                path.push(i);
                compare_node(prev, current, path, out)?;
                path.pop();
            }
        }
        (Control::Text { label: a, error_style: ea }, Control::Text { label: b, error_style: eb }) => {
            if a != b {
                emit(Property::Label(b))
            }
            if ea != eb {
                emit(Property::ErrorStyle(*eb))
            }
        }
        (Control::Field { label: a, value: x }, Control::Field { label: b, value: y })
            if a == b =>
        {
            if x != y {
                emit(Property::FieldValue(y))
            }
        }
        (
            Control::Canvas(crate::canvas::Canvas {
                label: a,
                width: aw,
                height: ah,
                ink: ai,
                shapes: old_shapes,
            }),
            Control::Canvas(crate::canvas::Canvas {
                label: b,
                width: bw,
                height: bh,
                ink: bi,
                shapes,
            }),
        ) if (a, aw, ah, ai) == (b, bw, bh, bi) => {
            if old_shapes != shapes {
                emit(Property::Shapes(shapes));
            }
        }
        (Control::Map(a), Control::Map(b))
            if a.center == b.center && a.zoom == b.zoom && a.recenter == b.recenter
                && a.pins == b.pins && a.overlays.len() == b.overlays.len() =>
        {
            let changed: Vec<_> = a.overlays.iter().zip(&b.overlays).enumerate()
                .filter_map(|(index, (old, new))| (old != new).then_some((index, new)))
                .collect();
            if !changed.is_empty() {
                emit(Property::MapOverlays(changed));
            }
        }
        (Control::List { items: old_items }, Control::List { items }) if next.style.is_some() => {
            if old_items != items {
                emit(Property::Items(items));
            }
        }
        (a, b) if a == b => {}
        _ => return None,
    }
    Some(())
}
