//! The shadow tree of a spec surface ([spec surface renderer](../../../docs/spec/spec-renderer.md)). A spec surface is drawn by the
//! workbench from the tree that its plugin declares as data: the shadow tree resolves that spec against the surface state of the plugin
//! UI protocol (docs/spec/plugin-ui.md), applies the messages of the service once per frame with the reader of the protocol, windows
//! every list, keeps the drafts of the text widgets, and gives the dispatcher the resolved nodes that the generated components draw. No
//! code of this module draws. It holds the same rules as spec_surface.go of the mygo workbench.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
    sync::LazyLock,
};

use gpui_kit::{
    AnyElement, App, AppContext, Bounds, ElementId, Entity, Focusable, InteractiveElement,
    IntoElement, ParentElement, Pixels, Rgba, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window,
    base::{
        ElementExt,
        input::{InputEvent, InputState},
        slider::{SliderEvent, SliderState},
    },
    div, point, px,
};

use crate::binder::Press;
use crate::components::FrameLook;
use crate::components_controls::{Choice, SelectOption};
use crate::events::Event;
use crate::spec_kinds::{SPEC_TOKENS, generated_spec_props, spec_token};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use soksak_sok::ui_protocol::{
    UiCaps, UiRow, UiSurface, UiUndo, apply_ui_message, ui_surface_bytes,
};

/// Held is the window of a list that core holds, as the renderer reads it: the length of the list, the index of the first held row
/// and the held rows.
struct Held<'a> {
    length: usize,
    from: usize,
    rows: &'a [UiRow],
}

/// SpecReply is the reply of a message of the service.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpecReply {
    pub outcome: String,
    pub current: u64,
}

/// SpecAnswer answers the view call of a message with its reply or the text of its refusal.
pub type SpecAnswer = Box<dyn FnOnce(Result<SpecReply, String>)>;

/// SpecCall is a command that an element of a spec surface runs, with its resolved params and the drawn revision.
#[derive(Clone, Debug, PartialEq)]
pub struct SpecCall {
    pub command: String,
    pub params: Map<String, Value>,
    pub revision: u64,
}

/// SpecRowsRequest is the event ui.rows that asks the service for the rows of a window.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpecRowsRequest {
    pub surface: String,
    pub list: String,
    pub from: usize,
    pub count: usize,
    pub revision: u64,
}

/// SpecScrolled is the event ui.scrolled: the visible rows of a drawn list, the length of the list and whether its last row is
/// visible ([plugin UI](../../../docs/spec/plugin-ui.md#messages)).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpecScrolled {
    pub surface: String,
    pub list: String,
    pub first: usize,
    pub visible: usize,
    pub length: usize,
    #[serde(rename = "atEnd")]
    pub at_end: bool,
}

/// SpecFrame is what a frame of a surface did: whether a message applied, whether a reply asked the service for the whole state, the
/// windows to ask for, the views of the lists that changed and the refusals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpecFrame {
    pub applied: bool,
    pub need_state: bool,
    pub rows: Vec<SpecRowsRequest>,
    pub scrolled: Vec<SpecScrolled>,
    pub refused: Vec<String>,
}

/// SpecDrawn is a resolved node: its kind, its place in the spec, its resolved props, its element name, the key of its row, its
/// events, its children, whether it is the empty row of a row not held, whether its surface is inert and the draft of its text widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpecDrawn {
    pub kind: String,
    pub path: String,
    pub props: Map<String, Value>,
    pub expose: String,
    pub item: String,
    pub events: BTreeMap<String, SpecCall>,
    pub children: Vec<SpecDrawn>,
    pub empty: bool,
    pub inert: bool,
    pub draft: String,
    /// The contexts that the holders of the node provide, as accent under a card of the tone end (F1987-6.97).
    pub context: Vec<String>,
    commit: Option<SpecCommit>,
    suggest: Option<DrawnSuggest>,
    /// suggestion is the open suggestion list of a text widget at the caret that its host reported (set_caret); its rows are drawn as
    /// the children of the node, the nodes of each row one after the other.
    pub suggestion: Option<SpecSuggestion>,
    /// caret is the caret, in code points, of the text widget that its host reported or that the answer of a suggestion gave, which
    /// the input places when its text follows a draft that the surface changed.
    pub caret: Option<usize>,
    /// list names the list of a drawn List, whose drawer reports its view and takes its scroll through it.
    pub list: Option<DrawnList>,
}

/// DrawnList is the list of a drawn List: its surface, its name, its stick ("end" or empty), the ui.scroll of the service that its
/// drawer has not taken ("start", "end" or empty), and the reports of the drawers of the surface, which its next frame reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnList {
    pub surface: String,
    pub id: String,
    pub stick: String,
    pub scroll: String,
    pub reports: SpecListReports,
}

/// SpecListReports holds what the List drawers of a surface reported in a draw: the view of each drawn list, the lists that took the
/// ui.scroll of the service, and whether a draw ran since the last frame. A drawer reports here because it draws while the window
/// renders, where nothing can reach the surface.
#[derive(Clone, Default)]
pub struct SpecListReports(Rc<RefCell<ListReports>>);

#[derive(Default)]
struct ListReports {
    drew: bool,
    views: BTreeMap<String, (usize, usize)>,
    taken: BTreeSet<String>,
}

impl PartialEq for SpecListReports {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for SpecListReports {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SpecListReports")
    }
}

impl SpecListReports {
    /// view reports the visible rows of the drawn list.
    pub fn view(&self, list: &str, first: usize, visible: usize) {
        self.0
            .borrow_mut()
            .views
            .insert(list.to_string(), (first, visible));
    }

    /// took reports that the drawer of list took the ui.scroll of the service.
    pub fn took(&self, list: &str) {
        self.0.borrow_mut().taken.insert(list.to_string());
    }
}

/// DrawnSuggest is the suggestion list of a drawn text widget: the list of its rows, the command of a chosen row, the item that draws a
/// row, and the drawn path and the spec pointer of that item.
#[derive(Clone, Debug, Default, PartialEq)]
struct DrawnSuggest {
    list: String,
    command: String,
    item: Option<Box<SpecNode>>,
    path: String,
    at: String,
}

/// SpecSuggestRow is a row of an open suggestion list: its key and the nodes that the item of the suggest draws for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpecSuggestRow {
    pub key: String,
    pub nodes: Vec<SpecDrawn>,
}

/// SpecSuggestion is the open suggestion list of a text widget: its rows and the key of its marked row; no rows while it is closed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpecSuggestion {
    pub rows: Vec<SpecSuggestRow>,
    pub mark: Option<String>,
}

/// SuggestState is the suggestion list of a text widget: the keys of the rows it shows, the marked row and whether Escape or a choice
/// closed it, until its rows change.
#[derive(Clone, Debug, Default)]
struct SuggestState {
    keys: Vec<String>,
    mark: Option<String>,
    closed: bool,
}

/// SpecSuggestSpec is the member suggest of a text widget: the list of its rows, the item that draws a row and the command of a choice.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct SpecSuggestSpec {
    #[serde(default)]
    list: String,
    #[serde(default)]
    item: Option<Box<SpecNode>>,
    #[serde(default)]
    command: String,
}

/// SPEC_EMPTY_ROW is the kind of the empty row that stands for a row of the window that core does not hold.
pub const SPEC_EMPTY_ROW: &str = "ListEmptyRow";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct SpecEvent {
    #[serde(default)]
    command: String,
    #[serde(default)]
    params: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpecCommit {
    #[serde(default)]
    command: String,
    #[serde(default = "spec_commit_value_name")]
    value_name: String,
    #[serde(default = "spec_commit_on")]
    on: Vec<String>,
    #[serde(default)]
    params: Map<String, Value>,
}

/// The protocol defaults of a commit: the draft goes in params.value, and the field commits on Enter and on blur.
fn spec_commit_value_name() -> String {
    "value".into()
}

fn spec_commit_on() -> Vec<String> {
    vec!["enter".into(), "blur".into()]
}

/// SpecNode is a node of a surface spec.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct SpecNode {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    props: Map<String, Value>,
    #[serde(default)]
    children: Vec<SpecNode>,
    #[serde(default)]
    item: Option<Box<SpecNode>>,
    #[serde(default)]
    on: Value,
    #[serde(default)]
    cases: BTreeMap<String, SpecNode>,
    #[serde(default)]
    default: Option<Box<SpecNode>>,
    #[serde(default)]
    when: Option<Map<String, Value>>,
    #[serde(default)]
    expose: String,
    #[serde(default)]
    press: Option<SpecEvent>,
    #[serde(default)]
    select: Option<SpecEvent>,
    #[serde(default)]
    commit: Option<SpecCommit>,
    #[serde(default)]
    suggest: Option<SpecSuggestSpec>,
    #[serde(default)]
    stick: String,
}

/// A message of the service that waits for the next frame, with the function that answers its view call.
struct SpecMessage {
    call: String,
    params: Value,
    answer: SpecAnswer,
}

/// SpecSurface is the shadow tree of one mounted spec surface.
pub struct SpecSurface {
    plugin: String,
    surface: String,
    spec: SpecNode,
    caps: UiCaps,
    /// max_bytes is the maxBytes of the ui.surfaces entry of the surface, the cap of bytes of its state, None for the cap stateBytes.
    max_bytes: Option<usize>,
    state: UiSurface,
    /// events are the events of the surface that the workbench has not taken yet.
    events: Vec<Event>,
    /// drawn_revision is the revision of the built tree and presented_revision the last one whose frame was presented.
    drawn_revision: u64,
    presented_revision: u64,
    pending: Vec<SpecMessage>,
    tree: Vec<SpecDrawn>,
    nodes: usize,
    dirty: bool,
    builds: usize,
    views: BTreeMap<String, (usize, usize)>,
    /// scrolled holds the last ui.scrolled of each list, and scrolls the ui.scroll of each list that its drawer has not taken.
    scrolled: HashMap<String, SpecScrolled>,
    scrolls: HashMap<String, String>,
    /// lists holds what the List drawers reported since the last frame.
    lists: SpecListReports,
    asked: HashMap<String, SpecRowsRequest>,
    in_flight: BTreeSet<String>,
    drafts: HashMap<(String, String), String>,
    /// suggests holds the suggestion list of each text widget, and carets the caret in code points that its host reported, by element
    /// name and row item.
    suggests: HashMap<(String, String), SuggestState>,
    carets: HashMap<(String, String), usize>,
    updates: usize,
    applied: usize,
    refused: BTreeMap<String, usize>,
    /// clock reads the time in milliseconds; received and applied_at hold the times of the messages received and applied in the last
    /// second, applies and layouts the start and the duration of the last 256 applies and builds (docs/spec/plugin-ui.md#load).
    clock: Rc<dyn Fn() -> f64>,
    received: Vec<f64>,
    applied_at: Vec<f64>,
    applies: Vec<(f64, f64)>,
    layouts: Vec<(f64, f64)>,
    /// texts holds the last text of each format by drawn path and spec pointer, which a format of a value that is no text keeps.
    texts: RefCell<HashMap<String, String>>,
    /// problems are the errors of drawing, each reported once.
    problems: RefCell<Vec<String>>,
    /// unfit is the first prop of the last build whose resolved value its component cannot draw, such as a color that names no theme
    /// token.
    unfit: RefCell<Option<String>>,
}

/// SpecProp is a prop of a generated component that a spec node of its kind must hold (required) or whose value names a theme token
/// (kind "color"); generated_spec_props holds them by kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpecProp {
    pub name: &'static str,
    pub kind: &'static str,
    pub required: bool,
}

/// SPEC_PROPS is the props of each generated kind.
static SPEC_PROPS: LazyLock<BTreeMap<&'static str, Vec<SpecProp>>> =
    LazyLock::new(generated_spec_props);

impl SpecSurface {
    /// new returns the shadow tree of surface of plugin with its spec, at revision 0 and with no tree until a state applies. The
    /// reader of the protocol (soksak_sok apply_ui_message) applies its messages under caps, which the host takes from
    /// DEFAULT_UI_CAPS, the caps of docs/spec/plugin-ui.json.
    pub fn new(plugin: &str, surface: &str, spec: &str, caps: UiCaps) -> Result<Self, String> {
        let raw: Value =
            serde_json::from_str(spec).map_err(|error| format!("ui {surface}: spec: {error}"))?;
        check_node(surface, &raw, "")?;
        let spec: SpecNode =
            serde_json::from_value(raw).map_err(|error| format!("ui {surface}: spec: {error}"))?;
        Ok(Self {
            plugin: plugin.into(),
            surface: surface.into(),
            spec,
            caps,
            max_bytes: None,
            state: UiSurface::new(),
            events: Vec::new(),
            drawn_revision: 0,
            presented_revision: 0,
            pending: Vec::new(),
            tree: Vec::new(),
            nodes: 0,
            dirty: false,
            builds: 0,
            views: BTreeMap::new(),
            scrolled: HashMap::new(),
            scrolls: HashMap::new(),
            lists: SpecListReports::default(),
            asked: HashMap::new(),
            in_flight: BTreeSet::new(),
            drafts: HashMap::new(),
            suggests: HashMap::new(),
            carets: HashMap::new(),
            updates: 0,
            applied: 0,
            refused: BTreeMap::new(),
            clock: Rc::new(spec_monotonic),
            received: Vec::new(),
            applied_at: Vec::new(),
            applies: Vec::new(),
            layouts: Vec::new(),
            texts: RefCell::default(),
            problems: RefCell::default(),
            unfit: RefCell::default(),
        })
    }

    /// set_max_bytes sets the cap of bytes of the state of the surface, the maxBytes of its ui.surfaces entry; None keeps the cap
    /// stateBytes ([caps](../../../docs/spec/plugin-ui.md#caps)).
    pub fn set_max_bytes(&mut self, max_bytes: Option<usize>) {
        self.max_bytes = max_bytes;
    }

    /// take_events returns the events of the surface since the last take (docs/spec/events.json), which the workbench queues.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// presented records that the frame which draws the tree was presented: workbench.ui.presented once per drawn revision.
    pub fn presented(&mut self) {
        if self.drawn_revision > self.presented_revision {
            self.presented_revision = self.drawn_revision;
            self.events.push(Event::now(
                "debug",
                "workbench.ui.presented",
                json!({"surface": self.surface, "revision": self.drawn_revision}),
            ));
        }
    }

    /// record_inert records a press, a key or a commit that reached the surface while its service is not running.
    fn record_inert(&mut self) {
        self.events.push(Event::now(
            "info",
            "workbench.ui.inert",
            json!({"surface": self.surface, "plugin": self.plugin}),
        ));
    }

    /// revision is the revision of the applied state.
    pub fn revision(&self) -> u64 {
        self.state.revision
    }

    /// inert reports whether the service of the surface is not running.
    pub fn inert(&self) -> bool {
        self.state.inert
    }

    /// builds is the number of times that the tree was built.
    pub fn builds(&self) -> usize {
        self.builds
    }

    /// set_clock gives the surface the clock of its load, in milliseconds.
    pub fn set_clock(&mut self, clock: Rc<dyn Fn() -> f64>) {
        self.clock = clock;
    }

    /// now reads the clock of the load of the surface, in milliseconds.
    pub fn now(&self) -> f64 {
        (self.clock)()
    }

    /// surface is the id of the surface.
    pub fn surface(&self) -> &str {
        &self.surface
    }

    /// offer holds a message of the service until the next frame; answer receives its reply then.
    pub fn offer(&mut self, call: &str, params: Value, answer: SpecAnswer) {
        let now = self.now();
        self.received.push(now);
        self.received.retain(|at| *at > now - 1000.0);
        self.pending.push(SpecMessage {
            call: call.into(),
            params,
            answer,
        });
    }

    /// frame applies the messages held since the last frame in their order, builds the tree once when one of them applied, refuses
    /// the frame when its tree holds more nodes than the cap, answers each message and asks for the windows that the held rows do not
    /// cover.
    pub fn frame(&mut self) -> SpecFrame {
        let mut frame = SpecFrame::default();
        if !self.pending.is_empty() {
            // undos holds the undo of each applied message of the frame; a tree over the cap nodes runs them in reverse order.
            let mut undos: Vec<UiUndo> = Vec::new();
            let in_flight = self.in_flight.clone();
            let mut applied_now = 0;
            let mut answers: Vec<(SpecAnswer, Result<SpecReply, String>)> = Vec::new();
            for message in std::mem::take(&mut self.pending) {
                self.updates += 1;
                if message.call == "ui.rows.reply" && !self.requested(&message.params) {
                    let stale = SpecReply {
                        outcome: "stale".into(),
                        current: self.state.revision,
                    };
                    answers.push((message.answer, Ok(stale)));
                    continue;
                }
                let started = self.now();
                let applied = apply_ui_message(
                    &mut self.state,
                    &message.call,
                    &message.params,
                    &self.caps,
                    self.max_bytes,
                );
                if let Ok((reply, _)) = &applied
                    && reply.outcome == "applied"
                {
                    let sample = (started, self.now() - started);
                    spec_last_256(&mut self.applies, sample);
                }
                match applied {
                    Err(refusal) => {
                        *self.refused.entry(refusal.reason.into()).or_default() += 1;
                        frame.refused.push(refusal.text.clone());
                        answers.push((message.answer, Err(refusal.text)));
                    }
                    Ok((reply, undo)) => {
                        match reply.outcome {
                            "need-state" => frame.need_state = true,
                            "applied" => {
                                undos.push(undo);
                                applied_now += 1;
                                if message.call == "ui.state" {
                                    self.in_flight.clear();
                                } else if message.call == "ui.rows.reply"
                                    && let Some(list) = message.params["list"].as_str()
                                {
                                    // A list that does not read holds no request in flight.
                                    self.in_flight.remove(list);
                                }
                            }
                            _ => {}
                        }
                        let reply = SpecReply {
                            outcome: reply.outcome.into(),
                            current: reply.current,
                        };
                        answers.push((message.answer, Ok(reply)));
                    }
                }
            }
            if applied_now > 0 {
                let (tree, nodes) = self.build();
                let unfit = self.unfit.take();
                if nodes > self.caps.nodes || unfit.is_some() {
                    for undo in undos.into_iter().rev() {
                        undo.undo(&mut self.state);
                    }
                    self.in_flight = in_flight;
                    // A tree over the cap is refused by the cap nodes; a prop that its component cannot draw is refused as a shape.
                    let (text, reason) = match unfit {
                        Some(text) if nodes <= self.caps.nodes => (text, "shape"),
                        _ => (
                            format!(
                                "ui {}: {nodes} nodes exceed the cap {}",
                                self.surface, self.caps.nodes
                            ),
                            "nodes",
                        ),
                    };
                    *self.refused.entry(reason.into()).or_default() += 1;
                    frame.refused.push(text.clone());
                    for answer in &mut answers {
                        answer.1 = Err(text.clone());
                    }
                } else {
                    (self.tree, self.nodes, self.dirty) = (tree, nodes, false);
                    self.applied += applied_now;
                    let now = self.now();
                    self.applied_at
                        .extend(std::iter::repeat_n(now, applied_now));
                    self.applied_at.retain(|at| *at > now - 1000.0);
                    frame.applied = true;
                    self.drawn_revision = self.state.revision;
                    for (_, answer) in &answers {
                        if let Ok(reply) = answer
                            && reply.outcome == "applied"
                        {
                            self.events.push(Event::now(
                                "debug",
                                "workbench.ui.applied",
                                json!({"surface": self.surface, "revision": reply.current}),
                            ));
                        }
                    }
                }
            }
            for (answer, result) in answers {
                answer(result);
            }
        }
        frame.rows = self.ask();
        frame.scrolled = self.scrolled_views();
        frame
    }

    /// scrolled_views returns the ui.scrolled of each drawn list whose view or length changed since its last ui.scrolled, by list
    /// name.
    fn scrolled_views(&mut self) -> Vec<SpecScrolled> {
        let mut changed = Vec::new();
        let views: Vec<(String, (usize, usize))> = self
            .views
            .iter()
            .map(|(list, view)| (list.clone(), *view))
            .collect();
        for (list, (first, visible)) in views {
            let length = self.held(&list).length;
            let now = SpecScrolled {
                surface: self.surface.clone(),
                list: list.clone(),
                first,
                visible,
                length,
                at_end: first + visible >= length,
            };
            if self.scrolled.get(&list) != Some(&now) {
                self.scrolled.insert(list, now.clone());
                changed.push(now);
            }
        }
        changed
    }

    /// unview forgets the view of list, which the host no longer draws; its next view is reported again.
    pub fn unview(&mut self, list: &str) {
        self.views.remove(list);
        self.scrolled.remove(list);
        self.scrolls.remove(list);
    }

    /// scroll keeps the ui.scroll of the service to the start or the end of the drawn list for its drawer, which takes it with
    /// scroll_request at the next frame ([plugin UI](../../../docs/spec/plugin-ui.md#messages)).
    pub fn scroll(&mut self, list: &str, to: &str) -> Result<(), String> {
        if to != "start" && to != "end" {
            return Err(
                "view call ui.scroll params must be {surface, list, to} with to start or end"
                    .to_string(),
            );
        }
        if !self.views.contains_key(list) {
            return Err(format!("ui {}: list {list} is not drawn", self.surface));
        }
        self.scrolls.insert(list.into(), to.into());
        self.dirty = true;
        Ok(())
    }

    /// scroll_request takes the scroll that the service asked for list, "start" or "end", and None when it asked none.
    pub fn scroll_request(&mut self, list: &str) -> Option<String> {
        self.scrolls.remove(list)
    }

    /// requested reports whether a rows reply has the range of the latest request of its list, or the shorter tail of that range at
    /// the end of the list.
    fn requested(&self, params: &Value) -> bool {
        let (Some(list), Some(from), Some(rows)) = (
            params["list"].as_str(),
            params["from"].as_u64(),
            params["rows"].as_array(),
        ) else {
            return true; // the reader refuses the shape.
        };
        let Some(request) = self.asked.get(list) else {
            return false;
        };
        let from = from as usize;
        let length = self.held(list).length;
        from == request.from
            && (rows.len() == request.count
                || rows.len() < request.count && from + rows.len() == length)
    }

    /// held returns the window of list that core holds, empty when the state has no such list.
    fn held(&self, list: &str) -> Held<'_> {
        match self.state.lists.get(list) {
            Some(window) => Held {
                length: usize::try_from(window.length).unwrap_or(usize::MAX),
                from: usize::try_from(window.from).unwrap_or(usize::MAX),
                rows: &window.rows,
            },
            None => Held {
                length: 0,
                from: 0,
                rows: &[],
            },
        }
    }

    /// drawing records that the host draws the tree of the surface, so its next frame reads the reports of its List drawers.
    pub fn drawing(&self) {
        self.lists.0.borrow_mut().drew = true;
    }

    /// take_list_reports applies what the List drawers reported in the draw since the last frame: the view of each drawn list, and the
    /// ui.scroll that a drawer took; a list that the draw left out forgets its view, which its next draw reports again. Without a draw
    /// since the last frame it changes nothing.
    pub fn take_list_reports(&mut self) {
        let reports = std::mem::take(&mut *self.lists.0.borrow_mut());
        if !reports.drew {
            return;
        }
        let left: Vec<String> = self
            .views
            .keys()
            .filter(|list| !reports.views.contains_key(*list))
            .cloned()
            .collect();
        for list in left {
            self.unview(&list);
        }
        for (list, (first, visible)) in reports.views {
            self.view(&list, first, visible);
        }
        for list in reports.taken {
            // The tree drawn again leaves the scroll that the drawer took.
            if self.scrolls.remove(&list).is_some() {
                self.dirty = true;
            }
        }
    }

    /// view records the visible rows of list that the host draws: first is the index of the first visible row and visible their
    /// number.
    pub fn view(&mut self, list: &str, first: usize, visible: usize) {
        if self.views.get(list) != Some(&(first, visible)) {
            self.views.insert(list.into(), (first, visible));
            self.dirty = true;
        }
    }

    /// window returns the range [from, end) of list that the renderer draws: the window around the visible rows when the host
    /// reported them, else the held window.
    fn window(&self, list: &str) -> (usize, usize) {
        let held = self.held(list);
        let window_rows = self.caps.window_rows;
        let Some(&(first, visible)) = self.views.get(list) else {
            return (held.from, held.from + held.rows.len().min(window_rows));
        };
        let first = first.min(held.length.saturating_sub(visible));
        let from = first.saturating_sub(visible);
        let end = (first + 2 * visible)
            .min(held.length)
            .min(from + window_rows);
        (from, end.max(from))
    }

    /// ask returns the requests of the windows that the held rows do not cover and that are not in flight.
    fn ask(&mut self) -> Vec<SpecRowsRequest> {
        let mut requests = Vec::new();
        if self.state.revision == 0 {
            return requests;
        }
        let lists: Vec<String> = self.views.keys().cloned().collect();
        for list in lists {
            if self.in_flight.contains(&list) {
                continue;
            }
            let (from, end) = self.window(&list);
            let held = self.held(&list);
            if end <= from || held.from <= from && end <= held.from + held.rows.len() {
                continue;
            }
            let request = SpecRowsRequest {
                surface: self.surface.clone(),
                list: list.clone(),
                from,
                count: end - from,
                revision: self.state.revision,
            };
            self.asked.insert(list.clone(), request.clone());
            self.in_flight.insert(list);
            requests.push(request);
        }
        requests
    }

    /// tree returns the drawn tree, built again when a view, a draft or the inert state changed it since the last build.
    pub fn tree(&mut self) -> Vec<SpecDrawn> {
        if self.dirty && self.state.revision > 0 {
            (self.tree, self.nodes) = self.build();
            self.dirty = false;
            // The open suggestion list of a text widget at the caret of its host draws its rows as the children of the widget.
            let mut tree = std::mem::take(&mut self.tree);
            self.attach_suggestions(&mut tree);
            self.tree = tree;
        }
        self.tree.clone()
    }

    /// attach_suggestions gives each text widget of nodes whose host reported a caret its open suggestion list and draws its rows as its
    /// children.
    fn attach_suggestions(&mut self, nodes: &mut [SpecDrawn]) {
        for node in nodes {
            self.attach_suggestions(&mut node.children);
            let Some(suggest) = node.suggest.clone() else {
                continue;
            };
            let Some(caret) = self
                .carets
                .get(&(node.expose.clone(), node.item.clone()))
                .copied()
            else {
                continue;
            };
            node.caret = Some(caret);
            let shown = self.suggest_rows(&suggest, &node.expose, &node.item, caret);
            if shown.rows.is_empty() {
                continue;
            }
            node.children
                .extend(shown.rows.iter().flat_map(|row| row.nodes.iter().cloned()));
            node.suggestion = Some(shown);
        }
    }

    /// caret returns the caret, in code points, of the text widget expose in the row item that its host reported, none while it has
    /// no focus.
    pub fn caret(&self, expose: &str, item: &str) -> Option<usize> {
        self.carets
            .get(&(expose.to_string(), item.to_string()))
            .copied()
    }

    /// set_caret records the caret, in code points, of the text widget expose in the row item that holds the focus, at which its
    /// suggestion list shows; none hides it.
    pub fn set_caret(&mut self, expose: &str, item: &str, caret: Option<usize>) {
        let key = (expose.to_string(), item.to_string());
        if self.carets.get(&key).copied() != caret {
            match caret {
                Some(caret) => self.carets.insert(key, caret),
                None => self.carets.remove(&key),
            };
            self.dirty = true;
        }
    }

    /// suggestions is the suggestion list of the text widget expose in the row item at caret, in code points: while the word before the
    /// caret starts with @, the rows of its list whose value name starts with the rest of the word, case-insensitive, each drawn by the
    /// item of the suggest, and the key of the marked row, the first one unless the arrows moved it; no rows while the word starts with no
    /// @ and after Escape or a choice until the choices change.
    pub fn suggestions(&mut self, expose: &str, item: &str, caret: usize) -> SpecSuggestion {
        match self.drawn_of(expose, item).and_then(|drawn| drawn.suggest) {
            Some(suggest) => self.suggest_rows(&suggest, expose, item, caret),
            None => {
                self.suggests
                    .remove(&(expose.to_string(), item.to_string()));
                SpecSuggestion::default()
            }
        }
    }

    fn suggest_rows(
        &mut self,
        suggest: &DrawnSuggest,
        expose: &str,
        item: &str,
        caret: usize,
    ) -> SpecSuggestion {
        let key = (expose.to_string(), item.to_string());
        let typed = if self.state.inert {
            None
        } else {
            spec_suggest_word(&self.draft(expose, item), caret)
        };
        let Some(typed) = typed else {
            self.suggests.remove(&key);
            return SpecSuggestion::default();
        };
        let prefix = typed.to_lowercase();
        let rows: Vec<UiRow> = self
            .held(&suggest.list)
            .rows
            .iter()
            .filter(|row| {
                word(row.value.get("name").unwrap_or(&Value::Null))
                    .unwrap_or_default()
                    .to_lowercase()
                    .starts_with(&prefix)
            })
            .cloned()
            .collect();
        let keys: Vec<String> = rows.iter().map(|row| row.key.clone()).collect();
        let state = self.suggests.entry(key).or_default();
        if state.keys != keys {
            *state = SuggestState {
                keys: keys.clone(),
                mark: keys.first().cloned(),
                closed: false,
            };
        }
        if state.closed || rows.is_empty() {
            return SpecSuggestion::default();
        }
        if !keys.iter().any(|key| Some(key) == state.mark.as_ref()) {
            state.mark = keys.first().cloned();
        }
        let mark = state.mark.clone();
        let rows = rows
            .iter()
            .enumerate()
            .map(|(i, row)| SpecSuggestRow {
                key: row.key.clone(),
                nodes: suggest.item.as_ref().map_or_else(Vec::new, |node| {
                    let mut count = 0;
                    self.resolve(
                        node,
                        &row.value,
                        &row.key,
                        &format!("{}/{i}", suggest.path),
                        &suggest.at,
                        &mut count,
                    )
                }),
            })
            .collect();
        SpecSuggestion { rows, mark }
    }

    /// suggest_key handles the key key of the open suggestion list of the text widget expose in the row item at caret: the arrows move
    /// the mark and wrap, Escape closes the list until its choices change, and Enter or Tab run its command with {name, text: draft,
    /// caret} and close it. It returns the command, none for a key that runs none.
    pub fn suggest_key(
        &mut self,
        expose: &str,
        item: &str,
        key: &str,
        caret: usize,
    ) -> Option<SpecCall> {
        let shown = self.suggestions(expose, item, caret);
        if shown.rows.is_empty() {
            return None;
        }
        let at = shown
            .rows
            .iter()
            .position(|row| Some(&row.key) == shown.mark.as_ref())
            .unwrap_or_default();
        let count = shown.rows.len();
        let state = self
            .suggests
            .get_mut(&(expose.to_string(), item.to_string()))?;
        self.dirty = true;
        match key {
            "ArrowDown" | "ArrowUp" => {
                let step = if key == "ArrowDown" { 1 } else { count - 1 };
                state.mark = Some(shown.rows[(at + step) % count].key.clone());
                return None;
            }
            "Escape" => {
                state.closed = true;
                return None;
            }
            "Enter" | "Tab" => state.closed = true,
            _ => return None,
        }
        let suggest = self.drawn_of(expose, item)?.suggest?;
        let chosen = &shown.rows[at].key;
        let name = self
            .held(&suggest.list)
            .rows
            .iter()
            .find(|row| &row.key == chosen)
            .and_then(|row| word(row.value.get("name").unwrap_or(&Value::Null)))
            .unwrap_or_default();
        let mut params = Map::new();
        params.insert("name".into(), Value::String(name));
        params.insert("text".into(), Value::String(self.draft(expose, item)));
        params.insert("caret".into(), json!(caret));
        Some(SpecCall {
            command: suggest.command,
            params,
            revision: self.state.revision,
        })
    }

    /// suggest_pick returns the command of a press of the row key of the open suggestion list of the text widget expose in the row item
    /// at caret, as Enter on it.
    pub fn suggest_pick(
        &mut self,
        expose: &str,
        item: &str,
        key: &str,
        caret: usize,
    ) -> Option<SpecCall> {
        if !self.suggest_mark(expose, item, key, caret)
            && self.suggestions(expose, item, caret).mark.as_deref() != Some(key)
        {
            return None;
        }
        self.suggest_key(expose, item, "Enter", caret)
    }

    /// suggest_mark marks the row key of the open suggestion list of the text widget expose in the row item at caret, and tells whether
    /// the mark moved.
    pub fn suggest_mark(&mut self, expose: &str, item: &str, key: &str, caret: usize) -> bool {
        let shown = self.suggestions(expose, item, caret);
        if shown.mark.as_deref() == Some(key) || !shown.rows.iter().any(|row| row.key == key) {
            return false;
        }
        if let Some(state) = self
            .suggests
            .get_mut(&(expose.to_string(), item.to_string()))
        {
            state.mark = Some(key.to_string());
        }
        self.dirty = true;
        true
    }

    /// suggested applies the answer {text, caret} of the command of a suggestion: the text becomes the draft of the text widget expose in
    /// the row item, and the caret, in code points, is returned for the host to place; none for an answer of no text, which changes
    /// nothing.
    pub fn suggested(&mut self, expose: &str, item: &str, answer: &Value) -> Option<usize> {
        let text = answer.get("text")?.as_str()?.to_string();
        let length = text.chars().count();
        self.set_draft(expose, item, &text);
        let caret = answer
            .get("caret")
            .and_then(Value::as_u64)
            .map_or(length, |caret| (caret as usize).min(length));
        self.carets
            .insert((expose.to_string(), item.to_string()), caret);
        Some(caret)
    }

    /// build resolves the spec against the surface state and the local state, and returns the tree and the number of its nodes.
    fn build(&mut self) -> (Vec<SpecDrawn>, usize) {
        let started = self.now();
        self.builds += 1;
        self.unfit.replace(None);
        let mut nodes = 0;
        let spec = self.spec.clone();
        let mut tree = self.resolve(&spec, &Value::Null, "", "0", "", &mut nodes);
        crate::spec_kinds::spec_provide(&mut tree, &[]);
        let sample = (started, self.now() - started);
        spec_last_256(&mut self.layouts, sample);
        (tree, nodes)
    }

    /// resolve returns the drawn nodes of node: none when its when test fails or a Switch has no case, else one. path is the drawn
    /// path and at the JSON pointer of the node in the spec.
    #[allow(clippy::too_many_arguments)]
    fn resolve(
        &self,
        node: &SpecNode,
        row: &Value,
        item: &str,
        path: &str,
        at: &str,
        nodes: &mut usize,
    ) -> Vec<SpecDrawn> {
        if let Some(test) = &node.when
            && !self.test(test, row, &format!("{at}/when"), path)
        {
            return Vec::new();
        }
        if node.kind == "Switch" {
            let on = self.value(&node.on, row, &format!("{at}/on"), path);
            if let Some(on) = word(&on).filter(|_| !on.is_null())
                && let Some(chosen) = node.cases.get(&on)
            {
                let case_at = format!("{at}/cases/{}", token(&on));
                return self.resolve(chosen, row, item, &format!("{path}/{on}"), &case_at, nodes);
            }
            return match &node.default {
                Some(default) => self.resolve(
                    default,
                    row,
                    item,
                    &format!("{path}/default"),
                    &format!("{at}/default"),
                    nodes,
                ),
                None => Vec::new(),
            };
        }
        if node.kind == "Each" {
            // Each draws its item once per element of its array, with the element as the row item:
            // (docs/spec/spec-renderer.md#generic-kinds).
            let items_at = format!("{at}/props/items");
            let items = node
                .props
                .get("items")
                .map_or(Value::Null, |items| self.value(items, row, &items_at, path));
            let (Value::Array(elements), Some(template)) = (items, &node.item) else {
                return Vec::new();
            };
            let item_at = format!("{at}/item");
            return elements
                .iter()
                .enumerate()
                .flat_map(|(i, element)| {
                    self.resolve(
                        template,
                        element,
                        item,
                        &format!("{path}/{i}"),
                        &item_at,
                        nodes,
                    )
                })
                .collect();
        }
        *nodes += 1;
        let mut drawn = SpecDrawn {
            kind: node.kind.clone(),
            path: path.into(),
            expose: node.expose.clone(),
            item: item.into(),
            inert: self.state.inert,
            ..SpecDrawn::default()
        };
        for (name, value) in &node.props {
            let value_at = format!("{at}/props/{}", token(name));
            drawn
                .props
                .insert(name.clone(), self.value(value, row, &value_at, path));
        }
        for prop in SPEC_PROPS.get(node.kind.as_str()).into_iter().flatten() {
            let Some(value) = drawn.props.get(prop.name) else {
                continue;
            };
            if prop.kind == "color"
                && !value
                    .as_str()
                    .is_some_and(|name| SPEC_TOKENS.contains(&name))
                && self.unfit.borrow().is_none()
            {
                let shown = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_string);
                self.unfit.replace(Some(format!(
                    "ui {}: color {shown} at {at}/props/{} is no theme token",
                    self.surface,
                    token(prop.name)
                )));
            }
        }
        for (name, event) in [("press", &node.press), ("select", &node.select)] {
            if let Some(event) = event {
                let call = SpecCall {
                    command: event.command.clone(),
                    params: self.params(&event.params, row, &format!("{at}/{name}/params"), path),
                    revision: self.state.revision,
                };
                drawn.events.insert(name.into(), call);
            }
        }
        if node.commit.is_some() || node.kind == "Field" || node.kind == "TextArea" {
            drawn.draft = self.draft(&node.expose, item);
            drawn.commit = node.commit.as_ref().map(|commit| SpecCommit {
                params: self.params(&commit.params, row, &format!("{at}/commit/params"), path),
                ..commit.clone()
            });
            // A suggestion list names the list of its rows and the command that a chosen row runs
            // (docs/spec/spec-renderer.md#generic-kinds).
            drawn.suggest = node
                .suggest
                .as_ref()
                .filter(|suggest| !suggest.list.is_empty() && !suggest.command.is_empty())
                .map(|suggest| DrawnSuggest {
                    list: suggest.list.clone(),
                    command: suggest.command.clone(),
                    item: suggest.item.clone(),
                    path: format!("{path}/suggest"),
                    at: format!("{at}/suggest/item"),
                });
        }
        for (i, child) in node.children.iter().enumerate() {
            drawn.children.extend(self.resolve(
                child,
                row,
                item,
                &format!("{path}/{i}"),
                &format!("{at}/children/{i}"),
                nodes,
            ));
        }
        if let (true, false, Some(template)) = (node.kind == "List", node.id.is_empty(), &node.item)
        {
            let (from, end) = self.window(&node.id);
            let held = self.held(&node.id);
            drawn.props.insert("length".into(), held.length.into());
            drawn.props.insert("from".into(), from.into());
            drawn.list = Some(DrawnList {
                surface: self.surface.clone(),
                id: node.id.clone(),
                stick: if node.stick == "end" {
                    "end".into()
                } else {
                    String::new()
                },
                scroll: self.scrolls.get(&node.id).cloned().unwrap_or_default(),
                reports: self.lists.clone(),
            });
            let item_at = format!("{at}/item");
            for index in from..end {
                let row_path = format!("{path}/{index}");
                match index
                    .checked_sub(held.from)
                    .and_then(|at| held.rows.get(at))
                {
                    Some(held_row) => drawn.children.extend(self.resolve(
                        template,
                        &held_row.value,
                        &held_row.key,
                        &row_path,
                        &item_at,
                        nodes,
                    )),
                    None => {
                        *nodes += 1;
                        drawn.children.push(SpecDrawn {
                            kind: SPEC_EMPTY_ROW.into(),
                            path: row_path,
                            empty: true,
                            inert: self.state.inert,
                            ..SpecDrawn::default()
                        });
                    }
                }
            }
        }
        vec![drawn]
    }

    /// value resolves a value (docs/spec/plugin-ui.md#surface-spec): a pointer into the state, a pointer into the value of the row
    /// (item: alone reads the whole row), a literal text, a format, or a literal. at is its JSON pointer in the spec.
    fn value(&self, value: &Value, row: &Value, at: &str, path: &str) -> Value {
        match value {
            Value::String(slot) if slot == "item:" => row.clone(),
            Value::String(slot) if slot.starts_with("item:/") => row
                .pointer(&slot["item:".len()..])
                .cloned()
                .unwrap_or(Value::Null),
            Value::String(slot) if slot.starts_with('/') => state_pointer(&self.state.state, slot),
            Value::Object(object)
                if object.len() == 1 && object.get("text").is_some_and(Value::is_string) =>
            {
                object["text"].clone()
            }
            Value::Object(object) if object.len() == 2 => {
                match (
                    object.get("format").and_then(Value::as_str),
                    object.get("values").and_then(Value::as_object),
                ) {
                    (Some(template), Some(values)) => {
                        Value::String(self.format(template, values, row, at, path))
                    }
                    _ => value.clone(),
                }
            }
            other => other.clone(),
        }
    }

    /// params resolves each value of the params of an event.
    fn params(
        &self,
        params: &Map<String, Value>,
        row: &Value,
        at: &str,
        path: &str,
    ) -> Map<String, Value> {
        params
            .iter()
            .map(|(name, value)| {
                let value_at = format!("{at}/{}", token(name));
                (name.clone(), self.value(value, row, &value_at, path))
            })
            .collect()
    }

    /// format writes template with each {name} replaced by the text of its value; a value that is no text, number, boolean or null
    /// is reported once and the format keeps its last text.
    fn format(
        &self,
        template: &str,
        values: &Map<String, Value>,
        row: &Value,
        at: &str,
        path: &str,
    ) -> String {
        let key = format!("{path}\u{0}{at}");
        // A template with a lone brace was refused by new, so it has pieces.
        let pieces = template_pieces(template).unwrap_or_default();
        let mut text = String::new();
        for (piece, is_name) in pieces {
            if !is_name {
                text.push_str(&piece);
                continue;
            }
            let value_at = format!("{at}/values/{}", token(&piece));
            let value = self.value(
                values.get(&piece).unwrap_or(&Value::Null),
                row,
                &value_at,
                path,
            );
            let Some(each) = word(&value) else {
                self.problem(format!(
                    "ui {}: format at {at} value {piece} is not a text, number, boolean or null",
                    self.surface
                ));
                return self.texts.borrow().get(&key).cloned().unwrap_or_default();
            };
            text.push_str(&each);
        }
        self.texts.borrow_mut().insert(key, text.clone());
        text
    }

    /// problem records an error of drawing once.
    fn problem(&self, text: String) {
        let mut problems = self.problems.borrow_mut();
        if !problems.contains(&text) {
            problems.push(text);
        }
    }

    /// problems are the errors of drawing so far, each once, in their order.
    pub fn problems(&self) -> Vec<String> {
        self.problems.borrow().clone()
    }

    /// test evaluates a when test: eq and ne compare two values as JSON values, in looks for a value in an array, empty holds for
    /// null, "", [] and {}, and not negates a test.
    fn test(&self, test: &Map<String, Value>, row: &Value, at: &str, path: &str) -> bool {
        let Some((op, operand)) = test.iter().next() else {
            return false;
        };
        match op.as_str() {
            "not" => !operand
                .as_object()
                .is_some_and(|inner| self.test(inner, row, &format!("{at}/not"), path)),
            "empty" => match self.value(operand, row, &format!("{at}/empty"), path) {
                Value::Null => true,
                Value::String(text) => text.is_empty(),
                Value::Array(items) => items.is_empty(),
                Value::Object(members) => members.is_empty(),
                _ => false,
            },
            "eq" | "ne" | "in" => {
                let Some([a, b]) = operand.as_array().map(Vec::as_slice) else {
                    return false;
                };
                let a = self.value(a, row, &format!("{at}/{op}/0"), path);
                let b = self.value(b, row, &format!("{at}/{op}/1"), path);
                match op.as_str() {
                    "in" => b
                        .as_array()
                        .is_some_and(|choices| choices.iter().any(|choice| json_equal(&a, choice))),
                    "eq" => json_equal(&a, &b),
                    _ => !json_equal(&a, &b),
                }
            }
            _ => false,
        }
    }

    /// set_draft sets the draft of the text widget expose in the row item, as the widget and core.ui.field.set set it.
    pub fn set_draft(&mut self, expose: &str, item: &str, value: &str) {
        self.drafts
            .insert((expose.into(), item.into()), value.into());
        self.dirty = true;
    }

    /// set_field sets the draft of the drawn text field expose in the row item to value, as core.ui.field.set does; a name that is no
    /// drawn Field or TextArea of the surface is refused ([local input](../../../docs/spec/spec-renderer.md#local-input)).
    pub fn set_field(&mut self, expose: &str, item: &str, value: &str) -> Result<(), String> {
        let text = self
            .drawn_of(expose, item)
            .is_some_and(|node| node.kind == "Field" || node.kind == "TextArea");
        if !text {
            return Err(match item {
                "" => format!("ui {}: {expose} is no drawn text field", self.surface),
                item => format!(
                    "ui {}: {expose} of row {item} is no drawn text field",
                    self.surface
                ),
            });
        }
        self.set_draft(expose, item, value);
        Ok(())
    }

    /// draft is the draft of the text widget expose in the row item.
    pub fn draft(&self, expose: &str, item: &str) -> String {
        self.drafts
            .get(&(expose.to_string(), item.to_string()))
            .cloned()
            .unwrap_or_default()
    }

    /// drawn_of returns the drawn node of the element expose in the row item.
    fn drawn_of(&mut self, expose: &str, item: &str) -> Option<SpecDrawn> {
        fn find(nodes: &[SpecDrawn], expose: &str, item: &str) -> Option<SpecDrawn> {
            nodes.iter().find_map(|node| {
                if node.expose == expose && node.item == item {
                    Some(node.clone())
                } else {
                    find(&node.children, expose, item)
                }
            })
        }
        find(&self.tree(), expose, item)
    }

    /// commit returns the command that the text widget expose in the row item commits on trigger, enter or blur: none while the
    /// surface is inert, for an Enter during a composition, or for a trigger that its commit does not name. The draft stays.
    pub fn commit(
        &mut self,
        expose: &str,
        item: &str,
        trigger: &str,
        composing: bool,
    ) -> Option<SpecCall> {
        let commit = self.drawn_of(expose, item)?.commit?;
        if self.state.inert {
            self.record_inert();
        }
        if self.state.inert || composing && trigger == "enter" {
            return None;
        }
        if !commit.on.iter().any(|on| on == trigger) {
            return None;
        }
        let mut params = commit.params;
        params.insert(commit.value_name, Value::String(self.draft(expose, item)));
        Some(SpecCall {
            command: commit.command,
            params,
            revision: self.state.revision,
        })
    }

    /// commit_key returns the command that the key key of the text widget expose in the row item commits: an Enter of no modifier
    /// ("Shift+Enter" breaks the line), not during a composition and not while its suggestion list is open, as commit gives it for
    /// enter.
    pub fn commit_key(
        &mut self,
        expose: &str,
        item: &str,
        key: &str,
        composing: bool,
        suggesting: bool,
    ) -> Option<SpecCall> {
        if key != "Enter" || suggesting {
            return None;
        }
        self.commit(expose, item, "enter", composing)
    }

    /// committed clears the draft of the text widget expose in the row item after its commit ran.
    pub fn committed(&mut self, expose: &str, item: &str) {
        self.set_draft(expose, item, "");
    }

    /// press returns the command that the event event of the element expose in the row item runs: none while the surface is inert.
    pub fn press(&mut self, expose: &str, item: &str, event: &str) -> Option<SpecCall> {
        let call = self.drawn_of(expose, item)?.events.remove(event)?;
        if self.state.inert {
            self.record_inert();
            return None;
        }
        Some(call)
    }

    /// service_ended makes the tree inert, drawn as it is, and returns the place and the text of the error display.
    pub fn service_ended(&mut self) -> (String, String) {
        self.state.inert = true;
        self.dirty = true;
        let plugin = &self.plugin;
        (
            format!("ui {plugin}"),
            format!("the service of {plugin} ended; its screens wait for it to start again"),
        )
    }

    /// elements are the element names that the spec declares, sorted, which core registers for the surface.
    pub fn elements(&self) -> Vec<String> {
        fn walk(node: &SpecNode, names: &mut BTreeSet<String>) {
            if !node.expose.is_empty() {
                names.insert(node.expose.clone());
            }
            // The rows of the suggestion list of a text widget are its element <expose>.suggest, the item of each row key.
            if !node.expose.is_empty() && node.suggest.is_some() {
                names.insert(format!("{}.suggest", node.expose));
            }
            node.children
                .iter()
                .chain(node.cases.values())
                .for_each(|child| walk(child, names));
            node.item
                .iter()
                .chain(node.default.iter())
                .for_each(|child| walk(child, names));
        }
        let mut names = BTreeSet::new();
        walk(&self.spec, &mut names);
        names.into_iter().collect()
    }
}

/// state_pointer returns the value at the JSON pointer pointer of the state, or null, without copying the state.
fn state_pointer(state: &Map<String, Value>, pointer: &str) -> Value {
    let rest = &pointer[1..];
    let (first, tail) = rest
        .split_once('/')
        .map_or((rest, None), |(first, tail)| (first, Some(tail)));
    let first = first.replace("~1", "/").replace("~0", "~");
    let found = state.get(&first).and_then(|value| match tail {
        Some(tail) => value.pointer(&format!("/{tail}")),
        None => Some(value),
    });
    found.cloned().unwrap_or(Value::Null)
}

/// json_equal reports whether a and b are equal JSON values: numbers by value and objects by members.
fn json_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            match (a.as_i64(), b.as_i64(), a.as_u64(), b.as_u64()) {
                (Some(a), Some(b), _, _) => a == b,
                (_, _, Some(a), Some(b)) => a == b,
                _ => a.as_f64() == b.as_f64(),
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| json_equal(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(name, a)| b.get(name).is_some_and(|b| json_equal(a, b)))
        }
        _ => a == b,
    }
}

/// spec_suggest_word is the rest of the word before caret, in code points, in draft while that word starts with @: the prefix that the
/// suggestion list filters by.
pub fn spec_suggest_word(draft: &str, caret: usize) -> Option<String> {
    let before: Vec<char> = draft.chars().take(caret).collect();
    let start = before
        .iter()
        .rposition(|ch| ch.is_whitespace())
        .map_or(0, |at| at + 1);
    let word: String = before[start..].iter().collect();
    word.strip_prefix('@').map(str::to_string)
}

/// spec_suggest_side is the side of the suggestion list of a text area: "above" the caret from top to bottom when the list of the
/// height list fits between the caret and the start edge of the window, else "below" when the window of the height window has more
/// room below than above, else "above". The margin to the window is 0.
pub fn spec_suggest_side(top: f32, bottom: f32, list: f32, window: f32) -> &'static str {
    if list <= top || window - bottom <= top {
        "above"
    } else {
        "below"
    }
}

/// word is the text of a value: a text, a number in the shortest form that reads back as the same number, true or false, and the
/// empty text for null; none for an array or an object.
fn word(value: &Value) -> Option<String> {
    match value {
        Value::Null => Some(String::new()),
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(match (number.as_i64(), number.as_u64(), number.as_f64()) {
            (Some(int), _, _) => int.to_string(),
            (_, Some(int), _) => int.to_string(),
            // JSON writes an integral number without a fraction (2, not 2.0).
            (_, _, Some(float)) if float.fract() == 0.0 && float.abs() < 1e21 => {
                format!("{float:.0}")
            }
            _ => number.to_string(),
        }),
        _ => None,
    }
}

/// token is name as a token of a JSON pointer.
fn token(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

/// template_pieces splits a format template into texts and names (true); {{ and }} write one brace, and a lone brace gives none.
fn template_pieces(template: &str) -> Option<Vec<(String, bool)>> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut chars = template.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' | '}' if chars.peek() == Some(&ch) => {
                chars.next();
                text.push(ch);
            }
            '{' => {
                let mut name = String::new();
                loop {
                    match chars.next()? {
                        '}' => break,
                        '{' => return None,
                        each => name.push(each),
                    }
                }
                pieces.push((std::mem::take(&mut text), false));
                pieces.push((name, true));
            }
            '}' => return None,
            each => text.push(each),
        }
    }
    pieces.push((text, false));
    Some(pieces)
}

/// MEMBERS are the members of a node of a surface spec.
const MEMBERS: [&str; 19] = [
    "kind",
    "props",
    "children",
    "id",
    "item",
    "on",
    "cases",
    "default",
    "when",
    "expose",
    "press",
    "commit",
    "select",
    "region",
    "virtual",
    "stick",
    "suggest",
    "keys",
    "autoFocus",
];

/// check_node refuses a node at the pointer at with a member that a node does not have, a when that is not one test, or a format
/// that names no value or has a lone brace, and checks the nodes inside it.
/// check_props refuses a node at the pointer at of a generated kind that misses a required prop, or whose color prop is a literal that
/// names no theme token. A color read from the state or a row is checked when the tree builds.
fn check_props(surface: &str, object: &Map<String, Value>, at: &str) -> Result<(), String> {
    let kind = object
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let props = object.get("props").and_then(Value::as_object);
    for prop in SPEC_PROPS.get(kind).into_iter().flatten() {
        let Some(value) = props.and_then(|props| props.get(prop.name)) else {
            if prop.required {
                return Err(format!(
                    "ui {surface}: node {kind} at {at} misses the prop {}",
                    prop.name
                ));
            }
            continue;
        };
        if let Some(text) = value.as_str()
            && prop.kind == "color"
            && text != "item:"
            && !text.starts_with("item:/")
            && !text.starts_with('/')
            && !SPEC_TOKENS.contains(&text)
        {
            return Err(format!(
                "ui {surface}: color {text} at {at}/props/{} is no theme token",
                token(prop.name)
            ));
        }
    }
    Ok(())
}

fn check_node(surface: &str, node: &Value, at: &str) -> Result<(), String> {
    let empty = Map::new();
    let object = node.as_object().unwrap_or(&empty);
    if let Some(name) = object.keys().find(|name| !MEMBERS.contains(&name.as_str())) {
        return Err(format!("ui {surface}: node at {at} has no member {name}"));
    }
    if let Some(when) = object.get("when") {
        check_test(surface, when, at, &format!("{at}/when"))?;
    }
    let mut values = BTreeMap::new();
    for (name, value) in object
        .get("props")
        .and_then(Value::as_object)
        .unwrap_or(&empty)
    {
        values.insert(format!("{at}/props/{}", token(name)), value);
    }
    if let Some(on) = object.get("on") {
        values.insert(format!("{at}/on"), on);
    }
    for slot in ["press", "select", "commit"] {
        let params = object
            .get(slot)
            .and_then(|event| event.get("params"))
            .and_then(Value::as_object);
        for (name, value) in params.unwrap_or(&empty) {
            values.insert(format!("{at}/{slot}/params/{}", token(name)), value);
        }
    }
    for (pointer, value) in values {
        check_value(surface, value, &pointer)?;
    }
    check_props(surface, object, at)?;
    let mut nested = BTreeMap::new();
    for (i, child) in object
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        nested.insert(format!("{at}/children/{i}"), child);
    }
    if let Some(item) = object.get("item") {
        nested.insert(format!("{at}/item"), item);
    }
    for (name, each) in object
        .get("cases")
        .and_then(Value::as_object)
        .unwrap_or(&empty)
    {
        nested.insert(format!("{at}/cases/{}", token(name)), each);
    }
    if let Some(each) = object.get("default") {
        nested.insert(format!("{at}/default"), each);
    }
    for (pointer, each) in nested {
        check_node(surface, each, &pointer)?;
    }
    Ok(())
}

/// check_test refuses a when test of the node at node that is not exactly one of eq, ne, in, empty and not.
fn check_test(surface: &str, test: &Value, node: &str, at: &str) -> Result<(), String> {
    let refused = || format!("ui {surface}: when at {node} must be one of eq, ne, in, empty, not");
    let Some((op, operand)) = test
        .as_object()
        .filter(|object| object.len() == 1)
        .and_then(|object| object.iter().next())
    else {
        return Err(refused());
    };
    match op.as_str() {
        "not" => check_test(surface, operand, node, &format!("{at}/not")),
        "empty" => check_value(surface, operand, &format!("{at}/empty")),
        "eq" | "ne" | "in" => {
            let pair = operand
                .as_array()
                .filter(|pair| pair.len() == 2)
                .ok_or_else(refused)?;
            for (i, value) in pair.iter().enumerate() {
                check_value(surface, value, &format!("{at}/{op}/{i}"))?;
            }
            Ok(())
        }
        _ => Err(refused()),
    }
}

/// check_value refuses a format at the pointer at whose template has a lone brace or names no value of its values.
fn check_value(surface: &str, value: &Value, at: &str) -> Result<(), String> {
    let Some(object) = value.as_object().filter(|object| object.len() == 2) else {
        return Ok(());
    };
    let (Some(template), Some(values)) = (
        object.get("format").and_then(Value::as_str),
        object.get("values").and_then(Value::as_object),
    ) else {
        return Ok(());
    };
    let pieces = template_pieces(template)
        .ok_or_else(|| format!("ui {surface}: format at {at} has an unclosed brace"))?;
    if let Some((name, _)) = pieces
        .iter()
        .find(|(name, is_name)| *is_name && !values.contains_key(name))
    {
        return Err(format!(
            "ui {surface}: format at {at} names no value {name}"
        ));
    }
    for (name, each) in values {
        check_value(surface, each, &format!("{at}/values/{}", token(name)))?;
    }
    Ok(())
}

/// SpecPluginLoad is the entry of a plugin in the status core.ui.load (docs/spec/plugin-ui.md#load): the load of each service process
/// with the surfaces that it serves, the number of its mounted surfaces, the messages received and applied in the last second, the
/// refusals since start by reason, the nodes drawn, the bytes of its surface states, and the times of the last 256 applies and layouts.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecPluginLoad {
    pub plugin: String,
    pub processes: Vec<SpecProcessLoad>,
    pub surfaces: usize,
    pub updates_per_second: usize,
    pub applied_per_second: usize,
    pub refused: BTreeMap<String, usize>,
    pub nodes: usize,
    pub state_bytes: usize,
    pub apply_ms: SpecTimes,
    pub layout_ms: SpecLayoutTimes,
}

/// SpecProcessLoad is the load of one service process of a plugin: the surfaces that it serves, sorted, and their messages received
/// and applied in the last second.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecProcessLoad {
    pub surfaces: Vec<String>,
    pub updates_per_second: usize,
    pub applied_per_second: usize,
}

/// SpecTimes are the nearest-rank p50 and p95 and the max of samples in milliseconds; SpecLayoutTimes has no max.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct SpecTimes {
    pub p50: f64,
    pub p95: f64,
    pub max: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct SpecLayoutTimes {
    pub p50: f64,
    pub p95: f64,
}

/// SPEC_START is the origin of spec_monotonic.
static SPEC_START: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now);

/// spec_monotonic is the default clock of a surface: the milliseconds since the first read.
pub fn spec_monotonic() -> f64 {
    SPEC_START.elapsed().as_secs_f64() * 1000.0
}

/// spec_last_256 adds sample to samples and keeps the last 256.
fn spec_last_256(samples: &mut Vec<(f64, f64)>, sample: (f64, f64)) {
    samples.push(sample);
    if samples.len() > 256 {
        samples.drain(..samples.len() - 256);
    }
}

/// spec_times_of returns the times of the last 256 of samples in their order: the nearest-rank p50 and p95 and the max; zero without
/// one.
pub fn spec_times_of(samples: &[f64]) -> SpecTimes {
    let samples = &samples[samples.len().saturating_sub(256)..];
    if samples.is_empty() {
        return SpecTimes::default();
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = |p: f64| sorted[((p * sorted.len() as f64).ceil() as usize).max(1) - 1];
    SpecTimes {
        p50: rank(0.5),
        p95: rank(0.95),
        max: sorted[sorted.len() - 1],
    }
}

/// spec_merged_ms returns the durations of samples in the order of their starts.
fn spec_merged_ms(mut samples: Vec<(f64, f64)>) -> Vec<f64> {
    samples.sort_by(|a, b| a.0.total_cmp(&b.0));
    samples.into_iter().map(|(_, ms)| ms).collect()
}

/// spec_load_of returns the load of the plugins of surfaces at now, ordered by plugin, with the processes of each plugin by
/// process_of, ordered by their key.
pub fn spec_load_of(
    surfaces: &[&SpecSurface],
    process_of: impl Fn(&SpecSurface) -> String,
    now: f64,
) -> Vec<SpecPluginLoad> {
    type Gathered = (
        SpecPluginLoad,
        BTreeMap<String, SpecProcessLoad>,
        Vec<(f64, f64)>,
        Vec<(f64, f64)>,
    );
    let mut by_plugin: BTreeMap<String, Gathered> = BTreeMap::new();
    let since = |times: &[f64]| times.iter().filter(|at| **at > now - 1000.0).count();
    for surface in surfaces {
        let (load, processes, applies, layouts) =
            by_plugin.entry(surface.plugin.clone()).or_insert_with(|| {
                let load = SpecPluginLoad {
                    plugin: surface.plugin.clone(),
                    ..SpecPluginLoad::default()
                };
                (load, BTreeMap::new(), Vec::new(), Vec::new())
            });
        let (updates, applied) = (since(&surface.received), since(&surface.applied_at));
        load.surfaces += 1;
        load.updates_per_second += updates;
        load.applied_per_second += applied;
        load.nodes += surface.nodes;
        load.state_bytes += ui_surface_bytes(&surface.state);
        for (reason, count) in &surface.refused {
            *load.refused.entry(reason.clone()).or_default() += count;
        }
        let process = processes.entry(process_of(surface)).or_default();
        process.surfaces.push(surface.surface.clone());
        process.updates_per_second += updates;
        process.applied_per_second += applied;
        applies.extend_from_slice(&surface.applies);
        layouts.extend_from_slice(&surface.layouts);
    }
    by_plugin
        .into_values()
        .map(|(mut load, processes, applies, layouts)| {
            load.processes = processes
                .into_values()
                .map(|mut process| {
                    process.surfaces.sort();
                    process
                })
                .collect();
            load.apply_ms = spec_times_of(&spec_merged_ms(applies));
            let layout = spec_times_of(&spec_merged_ms(layouts));
            load.layout_ms = SpecLayoutTimes {
                p50: layout.p50,
                p95: layout.p95,
            };
            load
        })
        .collect()
}

/// SpecElements holds the element names of each mounted spec surface; an agent sees one group of elements per surface.
#[derive(Clone, Debug, Default)]
pub struct SpecElements {
    by_surface: BTreeMap<String, Vec<String>>,
}

impl SpecElements {
    /// register registers names for surface when it mounts.
    pub fn register(&mut self, surface: &str, names: Vec<String>) {
        self.by_surface.insert(surface.into(), names);
    }

    /// unregister removes the names of surface when it unmounts.
    pub fn unregister(&mut self, surface: &str) {
        self.by_surface.remove(surface);
    }

    /// declares reports whether a mounted spec surface registered name.
    pub fn declares(&self, name: &str) -> bool {
        self.by_surface
            .values()
            .any(|names| names.iter().any(|registered| registered == name))
    }

    /// groups returns the element names of each surface.
    pub fn groups(&self) -> BTreeMap<String, Vec<String>> {
        self.by_surface.clone()
    }
}

/// SpecDrawer draws a resolved node with the generated component of its kind, with the drawn children of the node.
pub type SpecDrawer = Rc<dyn Fn(&SpecDrawn, Vec<AnyElement>, &mut Window, &mut App) -> AnyElement>;

/// SpecDispatcher draws each resolved node by its kind. The kinds come from its sources: the generated code of the app and, for a
/// plugin installed at run time, the plan interpreter. A kind of no source is a gap, reported once, and draws nothing.
pub struct SpecDispatcher {
    host: String,
    report: Rc<dyn Fn(String)>,
    kinds: HashMap<String, SpecDrawer>,
    gaps: RefCell<BTreeSet<String>>,
}

impl SpecDispatcher {
    /// new returns the dispatcher of host with the kinds of sources; report receives the error of each gap.
    pub fn new(
        host: &str,
        report: Rc<dyn Fn(String)>,
        sources: Vec<BTreeMap<String, SpecDrawer>>,
    ) -> Self {
        let kinds = sources.into_iter().flatten().collect();
        Self {
            host: host.into(),
            report,
            kinds,
            gaps: RefCell::default(),
        }
    }

    /// drawer_of returns the drawer of kind, or records kind as a gap of surface.
    pub fn drawer_of(&self, surface: &str, kind: &str) -> Option<SpecDrawer> {
        if let Some(draw) = self.kinds.get(kind) {
            return Some(draw.clone());
        }
        if self.gaps.borrow_mut().insert(kind.into()) {
            (self.report)(format!(
                "ui {surface}: kind {kind} has no component in {}",
                self.host
            ));
        }
        None
    }

    /// gaps are the kinds that no source drew, sorted.
    pub fn gaps(&self) -> Vec<String> {
        self.gaps.borrow().iter().cloned().collect()
    }

    /// draw draws nodes of surface, each with the drawer of its kind and its children inside it.
    pub fn draw(
        &self,
        surface: &str,
        nodes: &[SpecDrawn],
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        nodes
            .iter()
            .filter_map(|node| {
                let draw = self.drawer_of(surface, &node.kind)?;
                let children = self.draw(surface, &node.children, window, cx);
                Some(draw(node, children, window, cx))
            })
            .collect()
    }
}

// The readings of a resolved node for the generated drawers (spec_kinds.rs): each reads one prop or one event of the node. A prop
// that is missing or of another shape reads as the zero of its type, as a param that the caller leaves out.

/// SpecPress runs the event of a drawn node by its element name, its row item and the event name, with the chosen value of a select. A
/// text widget reports through it too: "draft" with its text, "Enter", "Shift+Enter" or "Mod+Enter" for its keys and "blur"
/// (spec_input).
pub type SpecPress = Rc<dyn Fn(&str, &str, &str, Option<SharedString>, &mut Window, &mut App)>;

/// spec_text is the text of the prop of n: a string, or the JSON text of a number or a boolean.
pub fn spec_text(n: &SpecDrawn, prop: &str) -> String {
    n.props.get(prop).and_then(word).unwrap_or_default()
}

/// spec_name is the element name of the part prop of n: the name of n, a dot and prop; none when n has no name.
pub fn spec_name(n: &SpecDrawn, prop: &str) -> String {
    if n.expose.is_empty() {
        return String::new();
    }
    format!("{}.{prop}", n.expose)
}

/// spec_flag is the boolean prop of n.
pub fn spec_flag(n: &SpecDrawn, prop: &str) -> bool {
    n.props.get(prop).and_then(Value::as_bool).unwrap_or(false)
}

/// spec_choices is the options prop of n: each option an object {value, text, icon, count, disabled}, or a word that is its value and its text.
pub fn spec_choices(n: &SpecDrawn, prop: &str) -> Vec<Choice> {
    let Some(options) = n.props.get(prop).and_then(Value::as_array) else {
        return Vec::new();
    };
    options
        .iter()
        .map(|option| match option.as_object() {
            Some(object) => Choice {
                value: object
                    .get("value")
                    .and_then(word)
                    .unwrap_or_default()
                    .into(),
                text: object
                    .get("text")
                    .or_else(|| object.get("label"))
                    .and_then(word)
                    .unwrap_or_default()
                    .into(),
                icon: object.get("icon").and_then(word).map(SharedString::from),
                count: object
                    .get("count")
                    .and_then(Value::as_u64)
                    .map(|count| count as usize),
                disabled: object
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            },
            None => {
                let text: SharedString = word(option).unwrap_or_default().into();
                Choice {
                    value: text.clone(),
                    text,
                    icon: None,
                    count: None,
                    disabled: false,
                }
            }
        })
        .collect()
}

/// spec_now is the value prop of n, none when the prop is missing or null.
pub fn spec_now(n: &SpecDrawn, prop: &str) -> Option<String> {
    n.props
        .get(prop)
        .filter(|value| !value.is_null())
        .and_then(word)
}

/// spec_fraction is the fraction prop of n, none when it is no number.
pub fn spec_fraction(n: &SpecDrawn, prop: &str) -> Option<f32> {
    n.props
        .get(prop)
        .and_then(Value::as_f64)
        .map(|fraction| fraction as f32)
}

/// spec_count is the whole number prop of n, none while the prop is missing or no whole number of 0 or more.
pub fn spec_count(n: &SpecDrawn, prop: &str) -> Option<u32> {
    n.props
        .get(prop)
        .and_then(Value::as_u64)
        .and_then(|count| u32::try_from(count).ok())
}

/// SpecInput is the input state of the text widget of a drawn node, the draft that it last took from the surface and the subscription
/// that reports its events.
pub struct SpecInput {
    state: Entity<InputState>,
    seen: Rc<RefCell<String>>,
    /// open tells whether the suggestion list of the widget shows, so its keys go to the list.
    open: Rc<Cell<bool>>,
    _subscription: Subscription,
    _keys: Subscription,
}

/// SpecSlider is the slider state of a range of a drawn node: the state of the range, and the value of the drag that has not ended.
pub struct SpecSlider {
    state: Entity<SliderState>,
    dragged: Rc<Cell<Option<i64>>>,
    _subscription: Subscription,
}

/// spec_slider is the slider state of the range of n, which the window keeps under the drawn path of n. It takes its bounds min and max,
/// its step (1 when the node gives none) and its value from the number props of n. While no drag runs, it follows the value of the node; the
/// release of a drag reports the released value through press as the event "press" with the value as text
/// (docs/spec/components/controls.json, controlsSliderRange).
pub fn spec_slider(
    press: &SpecPress,
    n: &SpecDrawn,
    min: &str,
    max: &str,
    step: &str,
    value: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<SliderState> {
    let (min, max, value) = (spec_number(n, min), spec_number(n, max), spec_number(n, value));
    // A step that the node gives no positive number for is 1, the step of the range without a step.
    let step = match spec_number(n, step) {
        step if step > 0.0 => step,
        _ => 1.0,
    };
    let slider = window.use_keyed_state(
        ElementId::Name(format!("spec-slider/{}", n.path).into()),
        cx,
        move |window, cx| {
            let state = cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(step)
                    .default_value(value)
            });
            let dragged: Rc<Cell<Option<i64>>> = Rc::default();
            let subscription = cx.subscribe_in(&state, window, {
                let (press, expose, item, dragged) =
                    (press.clone(), n.expose.clone(), n.item.clone(), dragged.clone());
                move |_, _, event: &SliderEvent, window, cx| match event {
                    SliderEvent::Change(moved) => dragged.set(Some(moved.end().round() as i64)),
                    SliderEvent::Release(released) => {
                        dragged.set(None);
                        let text: SharedString = released.end().round().to_string().into();
                        press(&expose, &item, "press", Some(text), window, cx);
                    }
                }
            });
            SpecSlider {
                state,
                dragged,
                _subscription: subscription,
            }
        },
    );
    let (state, dragged) = {
        let slider = slider.read(cx);
        (slider.state.clone(), slider.dragged.get())
    };
    if dragged.is_none() && state.read(cx).value().end() != value {
        state.update(cx, |state, cx| state.set_value(value, window, cx));
    }
    state
}

/// spec_number is the number prop of n as a float, 0 when the node gives none.
pub fn spec_number(n: &SpecDrawn, prop: &str) -> f32 {
    n.props
        .get(prop)
        .and_then(Value::as_f64)
        .unwrap_or_default() as f32
}

/// spec_input is the input state of the text widget of n, which the window keeps under the drawn path of n: it shows the text prop
/// placeholder while it is empty and grows from the rows of n to its maxRows (docs/spec/spec-renderer.md#generic-kinds). Through press
/// it reports each change of its text as the event "draft" with the text, an Enter as "Enter", "Shift+Enter" or "Mod+Enter" (none
/// during a composition), and the loss of the focus as "blur"; the host sets the draft, commits by commit_key or on blur, and clears
/// the draft after a commit that ran. A draft that the surface changed, as a commit that cleared it, replaces the text.
pub fn spec_input(
    press: &SpecPress,
    n: &SpecDrawn,
    placeholder: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    let hint = spec_text(n, placeholder);
    let draft = n.draft.clone();
    let (press, expose, item) = (press.clone(), n.expose.clone(), n.item.clone());
    let input = window.use_keyed_state(
        ElementId::Name(format!("spec-input/{}", n.path).into()),
        cx,
        move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = InputState::new(window, cx)
                    .submit_on_enter(true)
                    .placeholder(hint);
                state.set_value(draft.clone(), window, cx);
                state
            });
            let seen = Rc::new(RefCell::new(draft));
            // The keys of the open suggestion list go to the list before the bindings of the input see them: GPUI dispatches the
            // actions of the bindings (Enter, MoveUp, MoveDown, Escape, IndentInline) before any key listener of an element, so only an
            // interceptor that stops the keystroke keeps them from the input (docs/spec/spec-renderer.md#generic-kinds).
            let open = Rc::new(Cell::new(false));
            let keys = {
                let (press, expose, item, open) =
                    (press.clone(), expose.clone(), item.clone(), open.clone());
                let (focus, input) = (state.read(cx).focus_handle(cx), state.downgrade());
                cx.intercept_keystrokes(move |event, window, cx| {
                    let Some(name) = SPEC_SUGGEST_KEYS
                        .iter()
                        .find(|(key, _)| *key == event.keystroke.key)
                        .map(|(_, name)| *name)
                    else {
                        return;
                    };
                    let composing = input
                        .upgrade()
                        .is_some_and(|input| input.read(cx).is_composing());
                    if !open.get()
                        || event.keystroke.modifiers.modified()
                        || composing
                        || !focus.is_focused(window)
                    {
                        return;
                    }
                    press(&expose, &item, name, None, window, cx);
                    cx.stop_propagation();
                })
            };
            let subscription = cx.subscribe_in(&state, window, {
                let seen = seen.clone();
                move |_, state, event: &InputEvent, window, cx| {
                    let (text, composing) = {
                        let state = state.read(cx);
                        (state.value(), state.is_composing())
                    };
                    match event {
                        InputEvent::Change => {
                            if *seen.borrow() != text.as_ref() {
                                seen.replace(text.to_string());
                                press(&expose, &item, "draft", Some(text.clone()), window, cx);
                            }
                            // The caret, in code points, at which the suggestion list of the widget shows.
                            let cursor = state.read(cx).cursor().min(text.len());
                            let caret = text[..cursor].chars().count().to_string();
                            press(&expose, &item, "caret", Some(caret.into()), window, cx);
                        }
                        InputEvent::PressEnter { secondary, shift } if !composing => {
                            let key = match (*shift, *secondary) {
                                (true, _) => "Shift+Enter",
                                (false, true) => "Mod+Enter",
                                (false, false) => "Enter",
                            };
                            press(&expose, &item, key, None, window, cx);
                        }
                        InputEvent::Blur => press(&expose, &item, "blur", None, window, cx),
                        _ => {}
                    }
                }
            });
            SpecInput {
                state,
                seen,
                open,
                _subscription: subscription,
                _keys: keys,
            }
        },
    );
    let (state, seen) = {
        let input = input.read(cx);
        input.open.set(
            n.suggestion
                .as_ref()
                .is_some_and(|shown| !shown.rows.is_empty()),
        );
        (input.state.clone(), input.seen.clone())
    };
    if *seen.borrow() != n.draft {
        seen.replace(n.draft.clone());
        let (draft, caret) = (n.draft.clone(), n.caret);
        state.update(cx, |state, cx| {
            state.set_value(draft.clone(), window, cx);
            // The caret that the answer of a suggestion gave, in code points, as a UTF-8 offset.
            if let Some(caret) = caret {
                let at = draft
                    .char_indices()
                    .nth(caret)
                    .map_or(draft.len(), |(at, _)| at);
                state.set_selected_range(at..at, cx);
            }
        });
    }
    state
}

/// spec_suggest_name is the element name of the rows of the suggestion list of the text widget n, `<expose>.suggest`; none for a node of
/// no name.
pub fn spec_suggest_name(n: &SpecDrawn) -> String {
    if n.expose.is_empty() {
        String::new()
    } else {
        format!("{}.suggest", n.expose)
    }
}

/// SPEC_SUGGEST_KEYS are the keys that an open suggestion list takes, by the name of GPUI and the name of the surface.
const SPEC_SUGGEST_KEYS: [(&str, &str); 5] = [
    ("down", "ArrowDown"),
    ("up", "ArrowUp"),
    ("escape", "Escape"),
    ("enter", "Enter"),
    ("tab", "Tab"),
];

/// spec_suggest_field draws field, the text input of n, with the suggestion list of its surface (docs/spec/spec-renderer.md#generic-kinds):
/// while n holds an open suggestion, children are the drawn nodes of its rows, which list, the generated suggestion list, shows
/// against the bounds of the field. While it is open, the arrows, Escape, Enter and Tab of no modifier are its keys: press reports each
/// by its name ("ArrowDown", "ArrowUp", "Escape", "Enter", "Tab") and the field does not see it; a press of a row reports "pick" and the
/// pointer over another row "mark", each with the key of the row. The host runs them through suggest_key, suggest_pick and
/// suggest_mark, and the answer of a command through suggested.
#[allow(clippy::too_many_arguments)]
pub fn spec_suggest_field(
    press: &SpecPress,
    n: &SpecDrawn,
    _look: FrameLook,
    children: Vec<AnyElement>,
    field: AnyElement,
    window: &mut Window,
    cx: &mut App,
    list: impl FnOnce(
        SharedString,
        Bounds<Pixels>,
        Vec<(SharedString, AnyElement)>,
    ) -> crate::components_generic::GenericSuggest,
) -> AnyElement {
    let id = format!("spec-suggest/{}", n.path);
    // The bounds of the field and of the caret of its input at the last prepaint, in window points: the list stands at the caret, as wide
    // as the field from it, or at the field while the input has drawn no caret. The input is the one that the field of n keeps.
    let bounds = window.use_keyed_state(ElementId::Name(id.clone().into()), cx, |_, _| {
        None::<(Bounds<Pixels>, Option<Bounds<Pixels>>)>
    });
    let input = spec_input(press, n, "hint", window, cx);
    let anchor = bounds.read(cx).map(|(field, caret)| match caret {
        Some(caret) => Bounds {
            origin: caret.origin,
            size: gpui_kit::size(
                (field.right() - caret.origin.x).max(px(0.)),
                caret.size.height,
            ),
        },
        None => field,
    });
    let open = n.suggestion.as_ref().filter(|shown| !shown.rows.is_empty());
    let shown = open.zip(anchor).map(|(shown, anchor)| {
        // The drawn nodes of the rows follow one another in children.
        let mut children = children.into_iter();
        let rows = shown
            .rows
            .iter()
            .map(|row| {
                let content = div()
                    .flex()
                    .items_center()
                    .children(children.by_ref().take(row.nodes.len()))
                    .into_any_element();
                (SharedString::from(row.key.clone()), content)
            })
            .collect();
        let (pick, mark) = (press.clone(), press.clone());
        let (expose, item) = (n.expose.clone(), n.item.clone());
        let (to, at) = (expose.clone(), item.clone());
        list(id.clone().into(), anchor, rows)
            .mark(shown.mark.clone().map(SharedString::from))
            .on_pick(move |key, window, cx| {
                pick(&expose, &item, "pick", Some(key.clone()), window, cx)
            })
            .on_hover(move |key, window, cx| mark(&to, &at, "mark", Some(key.clone()), window, cx))
    });
    // The keys of the open list reach it through the interceptor of spec_input.
    div()
        .relative()
        .w_full()
        .child(field)
        .children(shown)
        .on_prepaint(move |placed, _, cx| {
            let caret = input
                .read(cx)
                .prepaint_caret_geometry()
                .map(|geometry| geometry.cursor_bounds());
            if *bounds.read(cx) != Some((placed, caret)) {
                bounds.update(cx, |bounds, cx| {
                    *bounds = Some((placed, caret));
                    cx.notify();
                });
            }
        })
        .into_any_element()
}

/// spec_length is the required length prop of n in pixels; the mount refuses a node without it, so the reader never stands a length in.
pub fn spec_length(n: &SpecDrawn, prop: &str) -> Pixels {
    px(n.props
        .get(prop)
        .and_then(Value::as_f64)
        .unwrap_or_default() as f32)
}

/// spec_length_or is the length prop of n in pixels. A missing length reads fallback, the default of the spec param (bw for the top
/// line of a status bar).
pub fn spec_length_or(n: &SpecDrawn, prop: &str, fallback: Pixels) -> Pixels {
    match n.props.get(prop).and_then(Value::as_f64) {
        Some(length) => px(length as f32),
        None => fallback,
    }
}

/// spec_text_or is the text prop of n, or fallback, the default of its spec param, when the prop is missing or null.
pub fn spec_text_or(n: &SpecDrawn, prop: &str, fallback: &str) -> String {
    spec_now(n, prop).unwrap_or_else(|| fallback.to_string())
}

/// spec_optional_text is the text prop of n, none when the prop is missing or null.
pub fn spec_optional_text(n: &SpecDrawn, prop: &str) -> Option<SharedString> {
    spec_now(n, prop).map(SharedString::from)
}

/// spec_depth is the depth prop of n, a count of levels; a missing or negative one is 0.
pub fn spec_depth(n: &SpecDrawn, prop: &str) -> u32 {
    n.props
        .get(prop)
        .and_then(Value::as_f64)
        .map_or(0, |depth| depth.max(0.) as u32)
}

/// spec_select_options is the options prop of n as the options of a select: each a value, its text and its hint.
pub fn spec_select_options(n: &SpecDrawn, prop: &str) -> Vec<SelectOption> {
    let Some(options) = n.props.get(prop).and_then(Value::as_array) else {
        return Vec::new();
    };
    options
        .iter()
        .map(|option| match option.as_object() {
            Some(object) => SelectOption {
                value: object
                    .get("value")
                    .and_then(word)
                    .unwrap_or_default()
                    .into(),
                text: object
                    .get("text")
                    .or_else(|| object.get("label"))
                    .and_then(word)
                    .unwrap_or_default()
                    .into(),
                hint: object.get("hint").and_then(word).map(SharedString::from),
            },
            None => {
                let word: SharedString = word(option).unwrap_or_default().into();
                SelectOption {
                    value: word.clone(),
                    text: word,
                    hint: None,
                }
            }
        })
        .collect()
}

/// spec_size is the size prop of n, an array [width, height].
pub fn spec_size(n: &SpecDrawn, prop: &str) -> (Pixels, Pixels) {
    let axis = |at: usize| {
        let size = n.props.get(prop).and_then(Value::as_array);
        px(size
            .and_then(|size| size.get(at))
            .and_then(Value::as_f64)
            .unwrap_or(0.) as f32)
    };
    (axis(0), axis(1))
}

/// spec_color is the color of the theme token that the required color prop of n names. The mount refuses a literal that names no token
/// and the apply a token of the state that names none, so the reader never stands a color in.
pub fn spec_color(look: &FrameLook, n: &SpecDrawn, prop: &str) -> Rgba {
    spec_token(look, &spec_text_or(n, prop, "")).unwrap_or_default()
}

/// spec_color_or is the color of the theme token that the color prop of n names; a missing color prop names fallback, the default
/// token of its spec param.
pub fn spec_color_or(look: &FrameLook, n: &SpecDrawn, prop: &str, fallback: &str) -> Rgba {
    spec_token(look, &spec_text_or(n, prop, fallback)).unwrap_or_default()
}

/// spec_press is the press of the event of n, which runs it through press.
pub fn spec_press(press: &SpecPress, n: &SpecDrawn, event: &'static str) -> Press {
    let (press, expose, item) = (press.clone(), n.expose.clone(), n.item.clone());
    Rc::new(move |window, cx| press(&expose, &item, event, None, window, cx))
}

/// spec_choose is the handler of a chosen value of n, which runs its select event through press with the value.
/// It is the on_choose of a select: each chosen value gives the press that runs with the window and the app.
pub fn spec_choose(press: &SpecPress, n: &SpecDrawn) -> impl Fn(&SharedString) -> Press + 'static {
    let (press, expose, item) = (press.clone(), n.expose.clone(), n.item.clone());
    move |value: &SharedString| -> Press {
        let (press, expose, item, value) =
            (press.clone(), expose.clone(), item.clone(), value.clone());
        Rc::new(move |window, cx| press(&expose, &item, "select", Some(value.clone()), window, cx))
    }
}

/// spec_elapsed is the label of the time ms since a start: 5s, 1m 5s, 1h 2m
/// ([generic kinds](../../../docs/spec/spec-renderer.md#generic-kinds)).
pub fn spec_elapsed(ms: i64) -> String {
    let seconds = (ms / 1000).max(0);
    if seconds < 60 {
        return format!("{seconds}s");
    }
    if seconds < 3600 {
        return format!("{}m {}s", seconds / 60, seconds % 60);
    }
    format!("{}h {}m", seconds / 3600, seconds / 60 % 60)
}

/// spec_local_offset is the offset of the local time of the system at the clock ms, in minutes east of UTC.
pub fn spec_local_offset(ms: i64) -> i64 {
    jiff::Timestamp::from_millisecond(ms)
        .map(|at| i64::from(jiff::tz::TimeZone::system().to_offset(at).seconds()) / 60)
        .unwrap_or(0)
}

/// SPEC_MONTHS are the English names of the months of a date label.
const SPEC_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// spec_civil is the year, the month 1-12 and the day of the month of the day days since 1970-01-01 (the civil calendar).
fn spec_civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// spec_days is the days since 1970-01-01 of January 1 of year.
fn spec_days(year: i64) -> i64 {
    let y = year - 1;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    // March 1 of year - 1 counted as the civil algorithm counts it, then the 306 days to January 1 of year.
    let doe = yoe * 365 + yoe / 4 - yoe / 100;
    era * 146_097 + doe - 719_468 + 306
}

/// spec_time_label is the label of a clock time at, in the local time of offset, against the clock now (C199 of the room): HH:mm on the
/// day of now, the date before it on another day of its year (Dec 7 23:59, month 12 day 7 23:59) and with the year on another year (Jan 2,
/// 2025 08:00, year 2025 month 1 day 2 08:00), in Korean for a lang of ko; and the clock of the next change of the label, none for none.
fn spec_time_label(
    at: i64,
    now: i64,
    lang: &str,
    offset: &dyn Fn(i64) -> i64,
) -> (String, Option<i64>) {
    const DAY: i64 = 86_400_000;
    let local = at + offset(at) * 60_000;
    let shifted = now + offset(now) * 60_000;
    let (year, month, date) = spec_civil(local.div_euclid(DAY));
    let (today_year, _, _) = spec_civil(shifted.div_euclid(DAY));
    let minutes = local.rem_euclid(DAY) / 60_000;
    let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let korean = lang.starts_with("ko");
    if local.div_euclid(DAY) == shifted.div_euclid(DAY) {
        // The label changes at the next local midnight, where the day of now ends.
        return (
            clock,
            Some(shifted.div_euclid(DAY) * DAY + DAY - offset(now) * 60_000),
        );
    }
    let name = SPEC_MONTHS[(month - 1) as usize];
    if year == today_year {
        let new_year = spec_days(year + 1) * DAY;
        let next = Some(new_year - offset(new_year) * 60_000);
        return match korean {
            true => (format!("{month}월 {date}일 {clock}"), next),
            false => (format!("{name} {date} {clock}"), next),
        };
    }
    match korean {
        true => (format!("{year}년 {month}월 {date}일 {clock}"), None),
        false => (format!("{name} {date}, {year} {clock}"), None),
    }
}

/// spec_elapsed_label is the text of the ElapsedText node n at the frame clock now, in milliseconds, in the local time of the system
/// (spec_elapsed_label_at).
pub fn spec_elapsed_label(n: &SpecDrawn, now: u64) -> (String, Option<u64>) {
    spec_elapsed_label_at(n, now, &spec_local_offset)
}

/// spec_elapsed_label_at is the text of the ElapsedText node n at the frame clock now, in milliseconds: its prefix and the label of the
/// time since its start, and the clock of the next change of the label, at which the host draws its next frame; none for a node of no
/// start, which draws only its prefix. A node of the form time draws the time since its start for an hour and then the clock time of
/// its start (spec_time_label) in the local time of offset ([generic kinds](../../../docs/spec/spec-renderer.md#generic-kinds)).
pub fn spec_elapsed_label_at(
    n: &SpecDrawn,
    now: u64,
    offset: &dyn Fn(i64) -> i64,
) -> (String, Option<u64>) {
    let prefix = spec_text(n, "prefix");
    let Some(start) = n.props.get("start").and_then(Value::as_f64) else {
        return (prefix, None);
    };
    let (start, now) = (start as i64, now as i64);
    if spec_text(n, "form") == "time" && now - start >= 3_600_000 {
        let (label, next) = spec_time_label(start, now, &spec_text(n, "lang"), offset);
        return (
            format!("{prefix}{label}"),
            next.and_then(|at| u64::try_from(at).ok()),
        );
    }
    let seconds = ((now - start) / 1000).max(0);
    let step = if seconds < 3600 { 1000 } else { 60000 };
    let next = start + (seconds * 1000 / step + 1) * step;
    (
        format!("{prefix}{}", spec_elapsed(now - start)),
        u64::try_from(next).ok(),
    )
}

/// SpecClock is the one timer of a window that draws its elapsed texts again
/// ([generic kinds](../../../docs/spec/spec-renderer.md#generic-kinds)): a drawn label wants the next change of its text, the timer is
/// armed at the earliest such change, and the end of a frame that drew no elapsed text of a start stops it, as the tickers of mygo and
/// of the page do.
#[derive(Default)]
pub struct SpecClock {
    at: Option<u64>,
    drawn: bool,
    task: Option<gpui_kit::Task<()>>,
}

impl SpecClock {
    /// frame starts a frame of the window: no label of it was drawn yet.
    pub fn frame(&mut self) {
        self.drawn = false;
    }

    /// wants records that a drawn label changes at next and tells whether the timer is to be armed at next: none is armed, or it is
    /// armed later.
    pub fn wants(&mut self, next: u64) -> bool {
        self.drawn = true;
        if self.at.is_some_and(|at| at <= next) {
            return false;
        }
        self.at = Some(next);
        true
    }

    /// framed ends a frame of the window and tells whether it stopped the timer: one is armed and the frame drew no elapsed text of a
    /// start. Dropping the task cancels the timer.
    pub fn framed(&mut self) -> bool {
        if self.drawn || self.at.is_none() {
            return false;
        }
        self.at = None;
        self.task = None;
        true
    }

    /// fired records that the timer ran.
    pub fn fired(&mut self) {
        self.at = None;
        self.task = None;
    }
}

/// SpecClocks holds the clock of each window that draws spec trees; a window whose clock is idle at the end of a frame holds none.
#[derive(Default)]
struct SpecClocks(std::collections::HashMap<gpui_kit::WindowId, SpecClock>);

impl gpui_kit::Global for SpecClocks {}

/// spec_clock_frame starts a frame of the spec trees of window: call it before the window draws them.
pub fn spec_clock_frame(window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    cx.default_global::<SpecClocks>()
        .0
        .entry(id)
        .or_default()
        .frame();
}

/// spec_clock_framed ends a frame of the spec trees of window: call it after the window drew them. The timer of the window stops when
/// the frame drew no elapsed text of a start.
pub fn spec_clock_framed(window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let clocks = &mut cx.default_global::<SpecClocks>().0;
    if let Some(clock) = clocks.get_mut(&id) {
        clock.framed();
        if clock.at.is_none() {
            clocks.remove(&id);
        }
    }
}

/// spec_clock is the text of the ElapsedText node n at the clock of the system, and arms the one timer of its window at the next change
/// of its label, which draws the window again.
pub fn spec_clock(n: &SpecDrawn, window: &mut Window, cx: &mut App) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    let (text, next) = spec_elapsed_label(n, now);
    let Some(next) = next else {
        return text;
    };
    let handle = window.window_handle();
    let id = handle.window_id();
    if !cx
        .default_global::<SpecClocks>()
        .0
        .entry(id)
        .or_default()
        .wants(next)
    {
        return text;
    }
    // timer clock elapsed text label: the label of an ElapsedText changes with time alone, so the next change of a drawn label is the
    // event.
    let timer = cx
        .background_executor()
        .timer(std::time::Duration::from_millis(next.saturating_sub(now)));
    let task = cx.spawn(async move |cx| {
        timer.await;
        cx.update(|cx| {
            if let Some(clock) = cx.default_global::<SpecClocks>().0.get_mut(&id) {
                clock.fired();
            }
            // silent: a window that closed before its timer fired has nothing to draw.
            let _ = handle.update(cx, |_, window, _| window.refresh());
        });
    });
    if let Some(clock) = cx.default_global::<SpecClocks>().0.get_mut(&id) {
        clock.task = Some(task);
    }
    text
}

/// SpecListMeasure is the scroll of a drawn list: from and count are the first drawn row and the number of drawn rows, length the length
/// of the list, top the scroll offset, viewport the visible height and content the scrolled height, which holds the space before and
/// after the drawn rows ([windowed lists](../../../docs/spec/spec-renderer.md#windowed-lists)).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpecListMeasure {
    pub from: usize,
    pub count: usize,
    pub length: usize,
    pub top: f32,
    pub viewport: f32,
    pub content: f32,
    pub before: f32,
    pub after: f32,
}

/// SpecListView is the view of a drawn list that its scroll measures: the height of a row, 0 while none is known, the first visible
/// row, the number of visible rows, whether the view is at the end, and the space of the rows before and after the drawn rows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpecListView {
    pub row: f32,
    pub first: usize,
    pub visible: usize,
    pub at_end: bool,
    pub before: f32,
    pub after: f32,
}

/// spec_list_measure is the view of a drawn list from its scroll m: the height of a row is the drawn height over the drawn rows; with
/// it, the first visible row is the row at the offset and the visible rows those that fill the viewport, else the drawn rows. The list
/// is at its end when the viewport reaches the end of the content.
pub fn spec_list_measure(m: &SpecListMeasure) -> SpecListView {
    let drawn = m.content - m.before - m.after;
    let row = if m.count > 0 && drawn > 0.0 {
        drawn / m.count as f32
    } else {
        0.0
    };
    let (first, visible) = if row > 0.0 {
        // The offset and the viewport are not negative here, so the floor and the ceiling are whole numbers of rows.
        let first = ((m.top / row).floor().max(0.0) as usize).min(m.length.saturating_sub(1));
        let visible = ((m.viewport / row).ceil().max(1.0) as usize).min(m.length - first);
        (first, visible)
    } else {
        (m.from, m.count)
    };
    SpecListView {
        row,
        first,
        visible,
        at_end: m.top + m.viewport >= m.content - 0.5,
        before: m.from as f32 * row,
        after: m.length.saturating_sub(m.from + m.count) as f32 * row,
    }
}

/// SpecListHeights is a drawn list of rows of their own heights: heights holds the measured height of each row of the list, 0 for a
/// row not measured yet, from and count are the drawn rows, top the scroll offset and viewport the visible height
/// ([windowed lists](../../../docs/spec/spec-renderer.md#windowed-lists)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpecListHeights {
    pub heights: Vec<f32>,
    pub from: usize,
    pub count: usize,
    pub top: f32,
    pub viewport: f32,
}

/// SpecListPlaced is the places of the rows of a SpecListHeights: the estimate of an unmeasured row, the sum of all heights, the
/// heights of the rows before and after the drawn rows, the first visible row, the number of visible rows, whether the view is at the
/// end, and the offset that shows the end row whole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpecListPlaced {
    pub estimate: f32,
    pub content: f32,
    pub before: f32,
    pub after: f32,
    pub first: usize,
    pub visible: usize,
    pub at_end: bool,
    pub end_top: f32,
}

/// spec_list_rows places the rows of h: an unmeasured row takes the mean of the measured rows, 0 while none is measured; first is the
/// row at the offset and visible the rows that start inside the viewport, the drawn rows while no row is measured.
pub fn spec_list_rows(h: &SpecListHeights) -> SpecListPlaced {
    let measured: Vec<f32> = h
        .heights
        .iter()
        .copied()
        .filter(|height| *height > 0.0)
        .collect();
    let mut p = SpecListPlaced::default();
    if !measured.is_empty() {
        p.estimate = measured.iter().sum::<f32>() / measured.len() as f32;
    }
    for (index, height) in h.heights.iter().enumerate() {
        let height = if *height > 0.0 { *height } else { p.estimate };
        if index < h.from {
            p.before += height;
        } else if index >= h.from + h.count {
            p.after += height;
        }
        if p.content <= h.top {
            p.first = index;
        }
        if p.content < h.top + h.viewport && p.content + height > h.top {
            p.visible += 1;
        }
        p.content += height;
    }
    if p.estimate == 0.0 {
        (p.first, p.visible) = (h.from, h.count);
    }
    p.at_end = h.top + h.viewport >= p.content - 0.5;
    p.end_top = (p.content - h.viewport).max(0.0);
    p
}

/// spec_stick_end tells whether the drawn list n keeps its view at its end: a list of stick end whose view was at its end.
pub fn spec_stick_end(n: &SpecDrawn, at_end: bool) -> bool {
    n.list.as_ref().is_some_and(|list| list.stick == "end") && at_end
}

/// SpecListKept is the scroll of a drawn list, which its scroll container keeps, the geometry of its last draw (its drawn rows, its
/// length, the space before and after them), the height of a row, whether its view was at its end, and its last reported view.
struct SpecListKept {
    scroll: ScrollHandle,
    from: usize,
    count: usize,
    length: usize,
    before: f32,
    after: f32,
    row: f32,
    at_end: bool,
    reported: Option<(usize, usize)>,
    /// The measured height of each row by its key and the key of each drawn index
    /// ([windowed lists](../../../docs/spec/spec-renderer.md#windowed-lists)).
    heights: HashMap<String, f32>,
    keys: HashMap<usize, String>,
}

/// spec_list draws the rows of the drawn List n, the elements children, each in the row box of row, in the generated list box of
/// list_box, inside a scroll container at look that fills its room ([windowed lists](../../../docs/spec/spec-renderer.md#windowed-lists)). Each
/// row box is measured by the key of its row when it is prepainted, and the space of the rows before and after the window is a box at the
/// sum of the heights of those rows, an unmeasured row at the mean (spec_list_rows). The scroll and the bounds
/// of the last draw give the view of the list, which the drawer reports to the surface for its next frame and asks a frame for when it
/// changed; the container then takes the ui.scroll of the service, else keeps the end of a list of stick end whose view was at its end.
pub fn spec_list(
    n: &SpecDrawn,
    children: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
    look: FrameLook,
    list_box: impl FnOnce(Vec<AnyElement>) -> AnyElement,
    row: impl Fn(AnyElement) -> AnyElement,
) -> AnyElement {
    let Some(list) = n.list.clone() else {
        return list_box(children.into_iter().map(row).collect());
    };
    let id = format!("spec-list {} {}", list.surface, list.id);
    let kept = window.use_keyed_state(ElementId::Name(id.clone().into()), cx, |_, _| {
        SpecListKept {
            scroll: ScrollHandle::new(),
            from: 0,
            count: 0,
            length: 0,
            before: 0.0,
            after: 0.0,
            row: 0.0,
            at_end: true,
            reported: None,
            heights: HashMap::new(),
            keys: HashMap::new(),
        }
    });
    // default: a list node always holds its from and its length, whole numbers that the surface wrote.
    let count_of = |prop: &str| {
        n.props
            .get(prop)
            .and_then(Value::as_u64)
            .unwrap_or_default() as usize
    };
    let (from, count, length) = (count_of("from"), children.len(), count_of("length"));
    // Each row box is measured by the key of its row when it is prepainted; a changed height asks one more frame. An empty row, which
    // core does not hold, is not measured.
    let keys: Vec<Option<String>> = n
        .children
        .iter()
        .map(|child| (!child.empty && !child.item.is_empty()).then(|| child.item.clone()))
        .collect();
    let rows: Vec<AnyElement> = children
        .into_iter()
        .zip(keys.iter().cloned())
        .map(|(child, key)| {
            let kept = kept.clone();
            div()
                .flex()
                .flex_col()
                .on_children_prepainted(move |bounds, window, cx| {
                    let (Some(key), Some(bounds)) = (key.clone(), bounds.first()) else {
                        return;
                    };
                    let height = f32::from(bounds.size.height);
                    let changed = kept.update(cx, |kept, _| {
                        height > 0.0 && kept.heights.insert(key, height) != Some(height)
                    });
                    if changed {
                        window.request_animation_frame();
                    }
                })
                .child(row(child))
                .into_any_element()
        })
        .collect();
    let (scroll, before, after, changed) = kept.update(cx, |kept, _| {
        for (i, key) in keys.iter().enumerate() {
            if let Some(key) = key {
                kept.keys.insert(from + i, key.clone());
            }
        }
        let heights = |kept: &SpecListKept, length: usize| -> Vec<f32> {
            (0..length)
                .map(|index| {
                    kept.keys
                        .get(&index)
                        .and_then(|key| kept.heights.get(key))
                        .copied()
                        .unwrap_or_default()
                })
                .collect()
        };
        // The view of the last draw, from the scroll that the container laid out and the heights that its rows measured; a list of no
        // last draw has no bounds and shows its drawn rows.
        let viewport = f32::from(kept.scroll.bounds().size.height);
        let view = spec_list_rows(&SpecListHeights {
            heights: heights(kept, kept.length),
            from: kept.from,
            count: kept.count,
            top: -f32::from(kept.scroll.offset().y),
            viewport,
        });
        let seen = if viewport > 0.0 {
            kept.at_end = view.at_end;
            (view.first, view.visible)
        } else {
            (from, count)
        };
        kept.row = view.estimate;
        let changed = kept.reported != Some(seen);
        kept.reported = Some(seen);
        list.reports.view(&list.id, seen.0, seen.1);
        (kept.from, kept.count, kept.length) = (from, count, length);
        let placed = spec_list_rows(&SpecListHeights {
            heights: heights(kept, length),
            from,
            count,
            top: -f32::from(kept.scroll.offset().y),
            viewport,
        });
        kept.before = placed.before;
        kept.after = placed.after;
        // The container lays the frame out after this draw, at the offset that it reads then.
        if list.scroll == "start" {
            kept.scroll.set_offset(point(px(0.0), px(0.0)));
        } else if list.scroll == "end" || (list.scroll.is_empty() && spec_stick_end(n, kept.at_end))
        {
            kept.scroll.scroll_to_bottom();
        }
        (kept.scroll.clone(), kept.before, kept.after, changed)
    });
    if !list.scroll.is_empty() {
        list.reports.took(&list.id);
    }
    if changed || !list.scroll.is_empty() {
        window.request_animation_frame();
    }
    // The rows scroll in the generated scroll box of the list, keyed by the list, which keeps its position in the scroll of the list.
    div()
        .id(ElementId::Name(id.into()))
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            crate::components_generic::GenericListScroll::new(&scroll, look)
                .child(div().flex_none().h(px(before)))
                .child(list_box(rows))
                .child(div().flex_none().h(px(after))),
        )
        .into_any_element()
}
