//! Typed Rust declarations lowered to Erosion's existing native screen format.
//!
//! ```compile_fail
//! use erosion_ui::declarative::button;
//! let _ = button::<String>("save", "Save").on_input(|value| value);
//! ```
//! ```compile_fail
//! use erosion_ui::declarative::submit_field;
//! let _ = submit_field::<bool>("name","Name","").on_input(|n: u32| n > 0);
//! ```
//! ```compile_fail
//! use erosion_ui::declarative::button;
//! button::<()>("save", "Save").shapes(vec![]);
//! ```
//! ```compile_fail
//! use erosion_ui::declarative::canvas;
//! canvas::<()>("plot", 100, 100).icon("star");
//! ```
use crate::{
    capabilities::Coordinate,
    design::{Elevation, Insets, SurfaceColor, Point, PointerPhase, Role},
    widgets::{self, ViewModifiers},
    Control, HostEvent, Node, Screen, ToolbarAction,
};
use std::{collections::HashMap, marker::PhantomData};

pub struct Button;
pub struct Input;
pub struct Submit;
pub struct Container;
pub struct Leaf;
pub struct Native;
pub use crate::{canvas::Canvas, design::Bubble, map::Map};
pub struct Toggle;
pub fn toggle<M>(key: &str, label: &str, checked: bool) -> ViewNode<M, Toggle> {
    typed(
        Control::Switch {
            label: label.into(),
            checked,
        }
        .key(key),
    )
}
impl<M> ViewNode<M, Toggle> {
    pub fn on_toggle(mut self, handler: fn(bool) -> M) -> Self {
        self.handlers().toggle = Some(handler);
        self
    }
}

pub struct Slider;
pub fn slider<M>(key: &str, label: &str, value: u16) -> ViewNode<M, Slider> {
    typed(
        Control::Slider {
            label: label.into(),
            value,
        }
        .key(key),
    )
}
impl<M> ViewNode<M, Slider> {
    pub fn on_slide(mut self, handler: fn(u16) -> M) -> Self {
        self.handlers().slide = Some(handler);
        self
    }
}

pub struct ChoiceList;
pub fn dropdown<M>(key: &str, label: &str, items: Vec<crate::Item>, selected: u32) -> ViewNode<M, ChoiceList> {
    typed(Control::Dropdown { label: label.into(), items, selected }.key(key))
}
pub fn choice_list<M>(key: &str, items: Vec<crate::Item>) -> ViewNode<M, ChoiceList> {
    typed(Control::List { items }.key(key))
}
impl<M> ViewNode<M, ChoiceList> {
    pub fn on_pick(mut self, handler: fn(u32) -> M) -> Self {
        self.handlers().pick = Some(handler);
        self
    }
}

pub struct IconButton;

/// A canvas uses logical coordinates and starts with no shapes or pointer bindings.
pub fn canvas<M>(key: &str, width: u16, height: u16) -> ViewNode<M, Canvas> {
    typed(
        Control::Canvas(crate::canvas::Canvas {
            label: String::new(),
            width,
            height,
            ink: false,
            shapes: Vec::new(),
        })
        .key(key),
    )
}

impl<M> ViewNode<M, Canvas> {
    fn canvas_mut(&mut self) -> &mut crate::canvas::Canvas {
        let Control::Canvas(canvas) = &mut self.node.control else {
            unreachable!()
        };
        canvas
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.canvas_mut().label = label.into();
        self
    }
    pub fn shapes(mut self, shapes: Vec<crate::design::Draw>) -> Self {
        self.canvas_mut().shapes = shapes;
        self
    }
    pub fn on_pointer(mut self, f: fn(PointerPhase, Vec<Point>) -> M) -> Self {
        self.canvas_mut().ink = true;
        self.handlers().pointer = Some(f);
        self
    }
    /// Receive begin, end, and cancel without intermediate movement samples.
    pub fn on_pointer_endpoints(mut self, f: fn(PointerPhase, Vec<Point>) -> M) -> Self {
        self.canvas_mut().ink = false;
        self.handlers().pointer = Some(f);
        self
    }
}

pub fn map<M>(key: &str, map: crate::map::Map) -> ViewNode<M, Map> {
    typed(Control::Map(map).key(key))
}
impl<M> ViewNode<M, Map> {
    /// Compass bearing at the top of the map, in degrees clockwise from north.
    pub fn on_map_heading(mut self, f: fn(f64) -> M) -> Self {
        self.handlers().heading = Some(f);
        self
    }
    pub fn on_map_idle(mut self, f: fn(Coordinate, f64) -> M) -> Self {
        self.handlers().camera = Some(f);
        self
    }
}

pub fn icon_button<M>(
    key: &str,
    label: &'static str,
    icon: &'static str,
) -> ViewNode<M, IconButton> {
    typed(
        Control::IconButton {
            label,
            icon,
            selected: false,
            filled: false,
        }
        .key(key),
    )
}
impl<M> ViewNode<M, IconButton> {
    pub fn selected(mut self, value: bool) -> Self {
        if let Control::IconButton { selected, .. } = &mut self.node.control {
            *selected = value;
        }
        self
    }
    pub fn filled(mut self, value: bool) -> Self {
        if let Control::IconButton { filled, .. } = &mut self.node.control {
            *filled = value;
        }
        self
    }
    pub fn on_press(mut self, msg: M) -> Self {
        self.handlers().press = Some(msg);
        self
    }
}

pub struct ViewNode<M, K = Leaf> {
    node: Node,
    own: Option<Handlers<M>>,
    bindings: Vec<(String, Handlers<M>)>,
    kind: PhantomData<K>,
}

type ControlHandler<M> = Box<dyn Fn(&str, &str, u32, &str, &serde_json::Value) -> Option<M> + Send + Sync>;
struct Handlers<M> {
    plugin: Option<ControlHandler<M>>,
    toggle: Option<fn(bool) -> M>,
    slide: Option<fn(u16) -> M>,
    pick: Option<fn(u32) -> M>,
    press: Option<M>,
    input: Option<fn(String) -> M>,
    pointer: Option<fn(PointerPhase, Vec<Point>) -> M>,
    heading: Option<fn(f64) -> M>,
    camera: Option<fn(Coordinate, f64) -> M>,
}
impl<M> Default for Handlers<M> {
    fn default() -> Self {
        Self {
            plugin: None,
            toggle: None,
            slide: None,
            pick: None,
            press: None,
            input: None,
            pointer: None,
            heading: None,
            camera: None,
        }
    }
}

#[derive(Default)]
pub struct Bindings<M> {
    direct: HashMap<String, Handlers<M>>,
    mapped: Option<MappedBindings<M>>,
}

type MappedBindings<M> = Box<dyn Fn(HostEvent) -> Result<M, HostEvent> + Send + Sync>;
impl<M: Clone> Bindings<M> {
    /// Unbound native events are returned to the application's platform handler.
    pub fn resolve(&self, event: HostEvent) -> Result<M, HostEvent> {
        let event = match self.resolve_direct(event) {
            Ok(msg) => return Ok(msg),
            Err(event) => event,
        };
        match &self.mapped {
            Some(resolve) => resolve(event),
            None => Err(event),
        }
    }

    fn resolve_direct(&self, event: HostEvent) -> Result<M, HostEvent> {
        match event {
            HostEvent::ControlEvent { ref key, ref library, ref control, version, event: ref name, ref payload } => {
                let message = self.direct.get(key).and_then(|h| h.plugin.as_ref())
                    .and_then(|handler| handler(library, control, version, name, payload));
                message.ok_or(event)
            }
            HostEvent::Press { ref key } => {
                self.direct.get(key).and_then(|h| h.press.clone()).ok_or(event)
            }
            HostEvent::Input { key, value } => match self.direct.get(&key).and_then(|h| h.input) {
                Some(f) => Ok(f(value)),
                None => Err(HostEvent::Input { key, value }),
            },
            HostEvent::Pointer { key, phase, points } => {
                match self.direct.get(&key).and_then(|h| h.pointer) {
                    Some(f) => Ok(f(phase, points)),
                    None => Err(HostEvent::Pointer { key, phase, points }),
                }
            }
            HostEvent::MapHeading { ref key, degrees } => self.direct.get(key)
                .and_then(|h| h.heading).map(|f| f(degrees)).ok_or(event),
            HostEvent::MapIdle { key, center, zoom } => {
                match self.direct.get(&key).and_then(|h| h.camera) {
                    Some(f) => Ok(f(center, zoom)),
                    None => Err(HostEvent::MapIdle { key, center, zoom }),
                }
            }
            HostEvent::Toggle { ref key, checked } => self
                .direct
                .get(key)
                .and_then(|h| h.toggle)
                .map(|f| f(checked))
                .ok_or(event),
            HostEvent::Slide { ref key, value } => self
                .direct
                .get(key)
                .and_then(|h| h.slide)
                .map(|f| f(value))
                .ok_or(event),
            HostEvent::Pick { ref key, id } => self
                .direct
                .get(key)
                .and_then(|h| h.pick)
                .map(|f| f(id))
                .ok_or(event),
            other => Err(other),
        }
    }
}

fn typed<M, K>(node: Node) -> ViewNode<M, K> {
    ViewNode {
        node,
        own: None,
        bindings: Vec::new(),
        kind: PhantomData,
    }
}
/// Contract implemented by a plugin's generated Rust bindings.
pub trait ControlContract {
    type Props: serde::Serialize;
    type Event;
    const LIBRARY: &'static str;
    const CONTROL: &'static str;
    const VERSION: u32;
    fn decode(event: &str, payload: &serde_json::Value) -> serde_json::Result<Self::Event>;
}
pub trait ContainerContract: ControlContract {}

pub fn plugin_control<C: ControlContract, M>(key: &str, props: C::Props,
    map: impl Fn(C::Event) -> Option<M> + Send + Sync + 'static) -> ViewNode<M,C> {
    let mut view = typed(Control::PluginControl {
        library: C::LIBRARY, control: C::CONTROL, version: C::VERSION,
        props: serde_json::to_value(props).expect("serializable plugin props"), children: Vec::new(),
    }.key(key));
    view.handlers().plugin = Some(Box::new(move |lib, control, version, event, payload| {
        if (lib,control,version) != (C::LIBRARY,C::CONTROL,C::VERSION) { return None; }
        match C::decode(event,payload) {
            Ok(value) => map(value),
            Err(error) => { eprintln!("Invalid {lib}/{control} event {event}: {error}"); None }
        }
    }));
    view
}

impl<M, C: ContainerContract> ViewNode<M,C> {
    pub fn plugin_children(mut self, children: Vec<ViewNode<M>>) -> Self {
        if let Control::PluginControl { children: slots, .. } = &mut self.node.control {
            *slots = lower(children, &mut self.bindings);
        }
        self
    }
}
pub fn from_node<M>(node: Node) -> ViewNode<M, Native> {
    typed(node)
}
pub fn text<M>(key: &str, label: impl Into<String>, role: Role) -> ViewNode<M> {
    typed(widgets::text(key, label, role))
}
pub fn button<M>(key: &str, label: &str) -> ViewNode<M, Button> {
    typed(widgets::button(key, label))
}
pub fn field<M>(key: &str, label: &str, value: &str) -> ViewNode<M, Input> {
    typed(widgets::field(key, label, value))
}
pub fn date<M>(key: &str, label: &str, value: &str) -> ViewNode<M, Input> {
    typed(
        Control::Date {
            label: label.into(),
            value: value.into(),
        }
        .key(key),
    )
}
pub fn overlay<M>(key: &str) -> ViewNode<M, Container> {
    typed(widgets::overlay(key, vec![]))
}
pub fn flow<M>(key: &str, gap: u16) -> ViewNode<M, Container> {
    typed(widgets::flow(key, gap, vec![]))
}
pub fn submit_field<M>(key: &str, label: &str, value: &str) -> ViewNode<M, Submit> {
    typed(
        Control::SubmitField {
            label: label.into(),
            value: value.into(),
        }
        .key(key),
    )
}
pub fn row<M>(key: &str) -> ViewNode<M, Container> {
    typed(widgets::row(key, vec![]))
}
pub fn column<M>(key: &str) -> ViewNode<M, Container> {
    typed(widgets::column(key, vec![]))
}
pub fn scroll<M>(key: &str) -> ViewNode<M, Container> {
    typed(widgets::scroll(key, vec![]))
}

impl<M, K> ViewNode<M, K> {
    pub fn anchored(self, corner: crate::design::Corner, width: u16, height: u16, inset: u16) -> Self {
        self.anchored_with_insets(corner, width, height, inset, inset)
    }
    /// Places an overlay child with independent horizontal and vertical edge distances.
    pub fn anchored_with_insets(mut self, corner: crate::design::Corner, width: u16, height: u16, horizontal: u16, vertical: u16) -> Self {
        self.node.style.get_or_insert_with(Default::default).placement = Some(crate::design::OverlayPlacement {
            corner, width, height, inset: vertical, horizontal_inset: (horizontal != vertical).then_some(horizontal),
        });
        self
    }
    fn handlers(&mut self) -> &mut Handlers<M> {
        self.own.get_or_insert_with(Handlers::default)
    }
    pub fn erase(self) -> ViewNode<M> {
        ViewNode {
            node: self.node,
            own: self.own,
            bindings: self.bindings,
            kind: PhantomData,
        }
    }
    pub fn accessibility_hint(mut self, hint: &'static str) -> Self {
        self.node = self.node.accessibility_hint(hint);
        self
    }
}
impl<M, K> ViewModifiers for ViewNode<M, K> {
    fn elevation(mut self, n: Elevation) -> Self {
        self.node = self.node.elevation(n);
        self
    }
    fn rounded(mut self, n: u16) -> Self {
        self.node = self.node.rounded(n);
        self
    }
    fn padding(mut self, n: impl Into<Insets>) -> Self {
        self.node = self.node.padding(n);
        self
    }
    fn margin(mut self, inset: impl Into<Insets>) -> Self {
        self.node = self.node.margin(inset);
        self
    }
    fn border(mut self, width: u16, color: SurfaceColor) -> Self {
        self.node = self.node.border(width, color);
        self
    }
    fn background(mut self, color: SurfaceColor) -> Self {
        self.node = self.node.background(color);
        self
    }
    fn spacing(mut self, gap: u16) -> Self {
        self.node = self.node.spacing(gap);
        self
    }
    fn surface(mut self) -> Self {
        self.node = self.node.surface();
        self
    }
    fn height(mut self, n: u16) -> Self {
        self.node = self.node.height(n);
        self
    }
    fn presence(mut self, value: crate::design::Presence) -> Self {
        self.node = self.node.presence(value);
        self
    }
    fn animate_layout(mut self, value: crate::design::Motion) -> Self {
        self.node = self.node.animate_layout(value);
        self
    }
    fn feedback(mut self, event_id: u64, effect: crate::design::Feedback) -> Self {
        self.node = self.node.feedback(event_id, effect);
        self
    }
    fn motion(mut self, value: crate::design::Motion) -> Self {
        self.node = self.node.motion(value);
        self
    }
    fn scale(mut self, value: f32) -> Self {
        self.node = self.node.scale(value);
        self
    }
    fn rotation(mut self, degrees: f32) -> Self {
        self.node = self.node.rotation(degrees);
        self
    }
    fn translation_x(mut self, value: i16) -> Self {
        self.node = self.node.translation_x(value);
        self
    }
    fn flexible(mut self) -> Self {
        self.node = self.node.flexible();
        self
    }
}
impl<M> ViewNode<M, Button> {
    pub fn enabled(mut self, value: bool) -> Self {
        if let Control::Button { enabled, .. } = &mut self.node.control {
            *enabled = value;
        }
        self
    }
    pub fn icon(mut self, symbol: &'static str) -> Self {
        if let Control::Button { icon, .. } = &mut self.node.control {
            *icon = Some(symbol);
        }
        self
    }
    pub fn on_press(mut self, msg: M) -> Self {
        self.handlers().press = Some(msg);
        self
    }
}
impl<M> ViewNode<M, Submit> {
    pub fn on_input(mut self, f: fn(String) -> M) -> Self {
        self.handlers().input = Some(f);
        self
    }
    pub fn on_submit(mut self, msg: M) -> Self {
        self.handlers().press = Some(msg);
        self
    }
}
impl<M> ViewNode<M, Input> {
    pub fn on_input(mut self, f: fn(String) -> M) -> Self {
        self.handlers().input = Some(f);
        self
    }
}
impl<M> ViewNode<M, Native> {
    /// Bind a legacy keyed native control while migrating its declaration.
    pub fn on_press(mut self, msg: M) -> Self {
        self.handlers().press = Some(msg);
        self
    }
    pub fn on_pointer(mut self, f: fn(PointerPhase, Vec<Point>) -> M) -> Self {
        self.handlers().pointer = Some(f);
        self
    }
    pub fn on_map_idle(mut self, f: fn(Coordinate, f64) -> M) -> Self {
        self.handlers().camera = Some(f);
        self
    }
}
impl<M, K> ViewNode<M, K> {
    pub fn accessibility_action(mut self, key: &'static str, label: &'static str, msg: M) -> Self {
        self.node = self.node.with_accessibility_action(key, label);
        self.bindings.push((
            key.into(),
            Handlers {
                press: Some(msg),
                ..Default::default()
            },
        ));
        self
    }
}

#[doc(hidden)]
pub trait Append<T> {
    fn append(self, children: &mut Vec<T>);
}
impl<M, K> Append<ViewNode<M>> for ViewNode<M, K> {
    fn append(self, children: &mut Vec<ViewNode<M>>) {
        children.push(self.erase())
    }
}
impl<M> Append<ViewNode<M>> for Node {
    fn append(self, children: &mut Vec<ViewNode<M>>) {
        children.push(typed(self))
    }
}
pub struct Fragment<M>(Vec<ViewNode<M>>);
pub fn fragment<M>() -> Fragment<M> {
    Fragment(vec![])
}
impl<M> Fragment<M> {
    pub fn with_children(self, children: Vec<ViewNode<M>>) -> Self {
        Self(children)
    }
}
impl<M> Append<ViewNode<M>> for Fragment<M> {
    fn append(self, children: &mut Vec<ViewNode<M>>) {
        children.extend(self.0)
    }
}
fn lower<M>(children: Vec<ViewNode<M>>, bindings: &mut Vec<(String, Handlers<M>)>) -> Vec<Node> {
    children
        .into_iter()
        .map(|c| {
            if let Some(own) = c.own {
                bindings.push((c.node.key.clone(), own));
            }
            bindings.extend(c.bindings);
            c.node
        })
        .collect()
}
impl<M> ViewNode<M, Container> {
    pub fn with_children(mut self, children: Vec<ViewNode<M>>) -> ViewNode<M> {
        let nodes = lower(children, &mut self.bindings);
        match &mut self.node.control {
            Control::Row { children }
            | Control::Column { children }
            | Control::Flow { children, .. }
            | Control::Overlay { children }
            | Control::Scroll { children } => *children = nodes,
            _ => unreachable!(),
        }
        self.erase()
    }
}
pub struct ToolbarItem<M>(ToolbarAction, M);
pub struct ToolbarButton(ToolbarAction);
pub fn toolbar_item(key: &'static str, label: &'static str, icon: &'static str) -> ToolbarButton {
    ToolbarButton(ToolbarAction {
        key,
        label,
        icon,
        enabled: true,
        hint: None,
    })
}
impl ToolbarButton {
    /// Displays a passive callout beneath this action while the app supplies a hint.
    pub fn hint(mut self, hint: Option<Bubble>) -> Self {
        self.0.hint = hint.filter(|bubble| !bubble.text.is_empty());
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.0.enabled = enabled;
        self
    }
    pub fn on_press<M>(self, msg: M) -> ToolbarItem<M> {
        ToolbarItem(self.0, msg)
    }
}
impl<M> Append<ToolbarItem<M>> for ToolbarItem<M> {
    fn append(self, items: &mut Vec<Self>) {
        items.push(self)
    }
}
pub struct ViewScreen<M> {
    screen: Screen,
    mapped: Option<MappedBindings<M>>,
    bindings: Vec<(String, Handlers<M>)>,
}
#[deprecated(note = "Use screen instead")]
pub use screen as strata_screen;

/// Creates a screen with the default Strata style. Use [`ViewScreen::theme`] to set its palette.
pub fn screen<M>(title: &str) -> ViewScreen<M> {
    ViewScreen {
        mapped: None,
        screen: widgets::strata_screen(title, vec![]),
        bindings: vec![],
    }
}
impl<M> ViewScreen<M> {
    pub fn title_badge(mut self, badge: Option<crate::design::TitleBadge>) -> Self {
        self.screen.root.style.get_or_insert_with(Default::default).title_badge = badge;
        self
    }
    pub fn content_layout(mut self, padding: impl Into<Insets>, spacing: u16) -> Self {
        let style = self.screen.root.style.get_or_insert_with(Default::default);
        style.padding_edges = Some(padding.into());
        style.spacing = Some(spacing);
        self
    }
    pub fn theme(mut self, theme: crate::design::Theme) -> Self {
        self.screen
            .root
            .style
            .get_or_insert_with(Default::default)
            .theme = Some(theme);
        self
    }
    pub fn busy(mut self, busy: bool) -> Self {
        self.screen.busy = busy;
        self
    }
    pub fn with_children(mut self, children: Vec<ViewNode<M>>) -> Self {
        if let Control::Column { children: nodes } = &mut self.screen.root.control {
            *nodes = lower(children, &mut self.bindings);
        }
        self
    }
    pub fn with_toolbar(mut self, items: Vec<ToolbarItem<M>>) -> Self {
        for ToolbarItem(item, msg) in items {
            self.bindings.push((
                item.key.into(),
                Handlers {
                    press: Some(msg),
                    ..Default::default()
                },
            ));
            self.screen.toolbar.push(item);
        }
        self
    }
    /// Lift all bound messages into a parent message type, including input payloads.
    pub fn map_msg<N>(self, map: impl Fn(M) -> N + Send + Sync + 'static) -> ViewScreen<N>
    where M: Clone + Send + Sync + 'static {
        let (screen, bindings) = self.lower_bindings();
        ViewScreen {
            screen,
            bindings: Vec::new(),
            mapped: Some(Box::new(move |event| bindings.resolve(event).map(&map))),
        }
    }

    pub fn into_parts(self) -> (Screen, Bindings<M>) {
        check_source_keys(&self.screen);
        self.lower_bindings()
    }

    fn lower_bindings(self) -> (Screen, Bindings<M>) {
        let mut table = HashMap::with_capacity(self.bindings.len());
        for (key, handlers) in self.bindings {
            match table.entry(key) {
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(handlers);
                }
                std::collections::hash_map::Entry::Occupied(e) => panic!(
                    "duplicate event source '{}' on screen '{}'",
                    e.key(),
                    self.screen.title
                ),
            }
        }
        (self.screen, Bindings { direct: table, mapped: self.mapped })
    }
}

/// Replaces the mounted bindings on every render, before the engine computes patches.
/// The engine checks the route before calling the application's event handler.
pub struct MountedView<M>(std::cell::RefCell<Option<Bindings<M>>>);
impl<M> Default for MountedView<M> {
    fn default() -> Self {
        Self(Default::default())
    }
}
impl<M: Clone> MountedView<M> {
    pub fn render(&self, view: ViewScreen<M>) -> Screen {
        let (screen, bindings) = view.into_parts();
        self.0.replace(Some(bindings));
        screen
    }
    pub fn dispatch(&self, event: HostEvent) -> Result<M, HostEvent> {
        match self.0.borrow().as_ref() {
            Some(table) => table.resolve(event),
            None => Err(event),
        }
    }
}

fn check_source_keys(screen: &Screen) {
    // Legacy nodes can still emit a keyed event even without an attached Rust binding.
    fn visit<'a>(node: &'a Node, register: &mut impl FnMut(&'a str)) {
        for (key, _) in &node.accessibility.actions {
            register(key);
        }
        match &node.control {
            Control::PluginControl { children, .. } => {
                register(&node.key);
                for child in children { visit(child, register); }
            }
            Control::Row { children }
            | Control::Column { children }
            | Control::Scroll { children }
            | Control::Flow { children, .. }
            | Control::Overlay { children } => {
                for child in children {
                    visit(child, register);
                }
            }
            Control::Text { .. } | Control::Progress { .. } | Control::Image { .. } => {}
            _ => register(&node.key),
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut register = |key| {
        assert!(
            seen.insert(key),
            "duplicate event source '{}' on screen '{}'",
            key,
            screen.title
        );
    };
    visit(&screen.root, &mut register);
    for item in &screen.toolbar {
        register(item.key);
    }
}

#[doc(hidden)]
pub trait Root {
    type Output;
    fn finish(self) -> Self::Output;
}
impl<M, K> Root for ViewNode<M, K> {
    type Output = ViewNode<M>;
    fn finish(self) -> Self::Output {
        self.erase()
    }
}
impl<M> Root for ViewScreen<M> {
    type Output = Self;
    fn finish(self) -> Self {
        self
    }
}
impl<M> Root for Fragment<M> {
    type Output = Self;
    fn finish(self) -> Self {
        self
    }
}
