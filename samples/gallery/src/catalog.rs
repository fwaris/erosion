use super::*;

struct Entry {
    open: Msg,
    key: &'static str,
    title: &'static str,
    terms: &'static str,
}

const GROUPS: &[(&str, &str, &[Entry])] = &[
    ("controls", "Controls & data", &[
        Entry { open: Msg::OpenPlugins, key: "plugin-controls", title: "Plugin controls", terms: "carousel webview browser slides native plugins" },
        Entry { open: Msg::Open(Exhibit::Inputs), key: "inputs", title: "Inputs & form state", terms: "text field switch toggle date slider progress counter" },
        Entry { open: Msg::Open(Exhibit::List), key: "list", title: "Keyed collections", terms: "list filter rows insert delete reorder selection" },
        Entry { open: Msg::OpenMonitor, key: "monitor", title: "Live monitor", terms: "stock ticker stream channel dashboard quotes" },
        #[cfg(feature = "charts")]
        Entry { open: Msg::OpenStaticCharts, key: "static-charts", title: "Static charts", terms: "line bar column pie donut area scatter dashed dotted histogram candlestick error bars box plot 3d surface graph plot axes grid labels weather temperature rainfall wind" },
        Entry { open: Msg::OpenProjects, key: "projects", title: "Projects", terms: "section navigation task editor draft filter state" },
    ]),
    ("presentation", "Layout & motion", &[
        Entry { open: Msg::Open(Exhibit::Layout), key: "layout", title: "Layout", terms: "row column wrap flow overlay adaptive panels" },
        Entry { open: Msg::Open(Exhibit::Motion), key: "motion", title: "Motion & navigation", terms: "animate animation reorder pulse shake modal sheet transition" },
    ]),
    ("native", "Media & device", &[
        Entry { open: Msg::Open(Exhibit::Video), key: "video", title: "Video surface", terms: "player clip playback" },
        Entry { open: Msg::Open(Exhibit::Ink), key: "ink", title: "Drawing surface", terms: "draw canvas ink pointer strokes" },
        Entry { open: Msg::Open(Exhibit::Device), key: "device", title: "Device utilities", terms: "battery charge monitor clipboard copy paste contact picker haptic feedback authentication verify biometrics secure storage save read delete" },
    ]),
];

pub(super) fn view(search: &str) -> d::Fragment<Msg> {
    let query = search.trim().to_lowercase();
    let groups: Vec<_> = GROUPS.iter().filter_map(|&(key, heading, exhibits)| {
        let matches: Vec<_> = exhibits.iter().filter(|e|
            e.title.to_lowercase().contains(&query) || e.terms.contains(&query)).collect();
        (!matches.is_empty()).then_some((key, heading, matches))
    }).collect();
    view! { d::fragment() {
        d::button("accent", "Change accent").on_press(Msg::ChangeAccent);
        d::field("search", "Search exhibits", search).on_input(Msg::Search);
        d::scroll("catalog").flexible() {
            for (group, heading, matches) in &groups {
                text(group, *heading, Role::Secondary);
                for entry in matches {
                    d::button(entry.key, entry.title).on_press(entry.open.clone());
                }
            }
            if groups.is_empty() { text("empty", "No exhibits match your search.", Role::Secondary); }
        }
    }}
}
