//! The shadow tree of a spec surface ([spec surface renderer](../../../docs/spec/spec-renderer.md)). A spec surface is drawn by the
//! workbench from the tree that its plugin declares as data: the shadow tree resolves that spec against the surface state of the plugin
//! UI protocol (docs/spec/plugin-ui.md), applies the messages of the service once per frame with the reader of the protocol, windows
//! every list, keeps the drafts of the text widgets, and gives the dispatcher the resolved nodes that the generated components draw. No
//! code of this module draws. It holds the same rules as spec_surface.go of the mygo workbench.

use std::{
    cell::{RefCell, RefMut},
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
    sync::LazyLock,
};

pub use crate::components_spec::*;
use crate::components_spec_kinds::{
    SPEC_TOKENS, generated_spec_field, generated_spec_parts, generated_spec_props,
};
use crate::events::Event;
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
    /// drafts names, for each event, the field whose draft a param reads at the event; the tree never holds the typed text, which can
    /// be a secret. value_name is the param of the value that a select chose.
    drafts: BTreeMap<String, BTreeMap<String, String>>,
    value_name: String,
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
#[serde(rename_all = "camelCase")]
struct SpecEvent {
    #[serde(default)]
    command: String,
    #[serde(default)]
    params: Map<String, Value>,
    #[serde(default = "spec_commit_value_name")]
    value_name: String,
}

/// draft_name is the field that a value of the form {draft} names: the typed text of that field of the same row.
fn draft_name(value: &Value) -> Option<&str> {
    let object = value.as_object().filter(|object| object.len() == 1)?;
    object.get("draft")?.as_str()
}

/// check_drafts refuses a press or a select of the spec whose param reads the draft of an element that the spec does not declare.
fn check_drafts(surface: &str, spec: &SpecNode) -> Result<(), String> {
    fn walk(
        node: &SpecNode,
        at: &str,
        names: &mut BTreeSet<String>,
        drafts: &mut Vec<(String, String)>,
    ) {
        if !node.expose.is_empty() {
            names.insert(node.expose.clone());
        }
        for (slot, event) in [("press", &node.press), ("select", &node.select)] {
            let Some(event) = event else { continue };
            let mut params: Vec<_> = event.params.iter().collect();
            params.sort_by_key(|(name, _)| name.as_str());
            for (name, value) in params {
                if let Some(field) = draft_name(value) {
                    drafts.push((format!("{at}/{slot}/params/{}", token(name)), field.into()));
                }
            }
        }
        for (i, child) in node.children.iter().enumerate() {
            walk(child, &format!("{at}/children/{i}"), names, drafts);
        }
        if let Some(item) = &node.item {
            walk(item, &format!("{at}/item"), names, drafts);
        }
        for (name, each) in &node.cases {
            walk(each, &format!("{at}/cases/{}", token(name)), names, drafts);
        }
        if let Some(default) = &node.default {
            walk(default, &format!("{at}/default"), names, drafts);
        }
    }
    let (mut names, mut drafts) = (BTreeSet::new(), Vec::new());
    walk(spec, "", &mut names, &mut drafts);
    match drafts.iter().find(|(_, name)| !names.contains(name)) {
        Some((at, name)) => Err(format!(
            "ui {surface}: draft at {at} names no element {name}"
        )),
        None => Ok(()),
    }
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

/// FieldState is a text widget: text is the text that it shows; clean is the text that it last took from its prop or sent by a commit, so
/// a person typed while text differs from it; base is the last value of its prop, None for a widget of none.
#[derive(Clone, Debug, Default, PartialEq)]
struct FieldState {
    text: String,
    clean: String,
    base: Option<String>,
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
    /// drafts holds each text widget by its element name and row item; a build of the tree gives a widget the new text of its prop.
    drafts: RefCell<HashMap<(String, String), FieldState>>,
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
        check_drafts(surface, &spec)?;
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
            drafts: RefCell::default(),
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
                length: usize::try_from(window.length).unwrap_or(usize::MAX), // default: a length beyond usize is a held window that holds every row
                from: usize::try_from(window.from).unwrap_or(usize::MAX), // default: a start beyond usize is a held window that starts after every row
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
                word(row.value.get("name").unwrap_or(&Value::Null)) // default: a row without a name reads as null, which is no word
                    .unwrap_or_default() // default: a row whose name is no word matches as the empty name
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
            .unwrap_or_default(); // default: without a marked row the first row is the mark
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
            .and_then(|row| word(row.value.get("name").unwrap_or(&Value::Null))) // default: a row without a name reads as null, which is no word
            .unwrap_or_default(); // default: no chosen row, or one without a name word, shows the empty text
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
        crate::components_spec_kinds::spec_provide(&mut tree, &[]);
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
            // The prop key is the row key of the nodes under an element; without it they keep the row key of the holder.
            let key = node.props.get("key");
            let key_at = format!("{at}/props/key");
            return elements
                .iter()
                .enumerate()
                .flat_map(|(i, element)| {
                    let own = key.map_or_else(
                        || item.to_string(),
                        // default: a key of no text is the empty row key, as on the page.
                        |key| word(&self.value(key, element, &key_at, path)).unwrap_or_default(),
                    );
                    self.resolve(
                        template,
                        element,
                        &own,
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
                let (mut values, mut drafts) = (Map::new(), BTreeMap::new());
                for (param, value) in &event.params {
                    match draft_name(value) {
                        Some(field) => {
                            drafts.insert(param.clone(), field.to_string());
                        }
                        None => {
                            values.insert(param.clone(), value.clone());
                        }
                    }
                }
                if !drafts.is_empty() {
                    drawn.drafts.insert(name.into(), drafts);
                }
                if name == "select" {
                    drawn.value_name = event.value_name.clone();
                }
                let call = SpecCall {
                    command: event.command.clone(),
                    params: self.params(&values, row, &format!("{at}/{name}/params"), path),
                    revision: self.state.revision,
                };
                drawn.events.insert(name.into(), call);
            }
        }
        let field = generated_spec_field(&node.kind);
        if node.commit.is_some() || field.is_some() {
            let now = field
                .and_then(|prop| drawn.props.get(prop))
                .and_then(Value::as_str);
            drawn.draft = self.field_text(&node.expose, item, now);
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
                scroll: self.scrolls.get(&node.id).cloned().unwrap_or_default(), // default: a list that never scrolled is at the scroll origin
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
                .unwrap_or(Value::Null), // default: a row pointer that names no member reads null, as a missing state value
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
        let pieces = template_pieces(template).unwrap_or_default(); // default: new refused a template with a lone brace, so this is never empty by error
        let mut text = String::new();
        for (piece, is_name) in pieces {
            if !is_name {
                text.push_str(&piece);
                continue;
            }
            let value_at = format!("{at}/values/{}", token(&piece));
            let value = self.value(
                values.get(&piece).unwrap_or(&Value::Null), // default: a template slot without a value reads null, as a missing state value
                row,
                &value_at,
                path,
            );
            let Some(each) = word(&value) else {
                self.problem(format!(
                    "ui {}: format at {at} value {piece} is not a text, number, boolean or null",
                    self.surface
                ));
                return self.texts.borrow().get(&key).cloned().unwrap_or_default(); // default: a format never drawn before shows the empty text after its problem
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
        self.field_of(expose, item).text = value.into();
        self.dirty = true;
    }

    /// field_of is the text widget expose in the row item.
    fn field_of(&self, expose: &str, item: &str) -> RefMut<'_, FieldState> {
        RefMut::map(self.drafts.borrow_mut(), |drafts| {
            drafts
                .entry((expose.into(), item.into()))
                .or_default() // default: a text widget drawn for the first time holds no text
        })
    }

    /// field_text is the text of the text widget expose in the row item, whose prop is now: a new prop replaces the text unless a person
    /// typed since.
    fn field_text(&self, expose: &str, item: &str, now: Option<&str>) -> String {
        let mut field = self.field_of(expose, item);
        if let Some(now) = now.filter(|now| field.base.as_deref() != Some(now)) {
            field.base = Some(now.into());
            if field.text == field.clean {
                field.text = now.into();
                field.clean = now.into();
            }
        }
        field.text.clone()
    }

    /// set_field sets the draft of the drawn text field expose in the row item to value, as core.ui.field.set does; a name that is no
    /// drawn field of the surface is refused ([local input](../../../docs/spec/spec-renderer.md#local-input)).
    pub fn set_field(&mut self, expose: &str, item: &str, value: &str) -> Result<(), String> {
        let text = self
            .drawn_of(expose, item)
            .is_some_and(|node| generated_spec_field(&node.kind).is_some());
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
            .borrow()
            .get(&(expose.to_string(), item.to_string()))
            .map(|field| field.text.clone())
            .unwrap_or_default() // default: a text widget that took no draft yet shows the empty draft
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

    /// commit returns the command that the text widget expose in the row item commits on trigger, enter, blur or input: none while the
    /// surface is inert, for an Enter during a composition, for a trigger that its commit does not name, or for the blur of a widget that
    /// shows its prop as it is. The draft stays.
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
        {
            let mut field = self.field_of(expose, item);
            if trigger == "blur" && field.base.is_some() && field.text == field.clean {
                return None;
            }
            field.clean = field.text.clone();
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

    /// committed clears the draft of the text widget expose in the row item after its commit by Enter ran; a widget of a prop now follows its
    /// prop instead.
    pub fn committed(&mut self, expose: &str, item: &str) {
        if self.field_of(expose, item).base.is_none() {
            self.set_draft(expose, item, "");
        }
    }

    /// event_drafts names the fields whose drafts the event event of the element expose in the row item reads.
    pub fn event_drafts(&mut self, expose: &str, item: &str, event: &str) -> Vec<String> {
        self.drawn_of(expose, item)
            .and_then(|mut drawn| drawn.drafts.remove(event))
            .into_iter()
            .flat_map(BTreeMap::into_values)
            .collect()
    }

    /// press returns the command that the event event of the element expose in the row item runs: none while the surface is inert.
    /// The params of the form {draft} read the typed text of their field now, and chosen, the value of a select, goes under its
    /// valueName.
    pub fn press(
        &mut self,
        expose: &str,
        item: &str,
        event: &str,
        chosen: Option<&str>,
    ) -> Option<SpecCall> {
        let mut drawn = self.drawn_of(expose, item)?;
        let mut call = drawn.events.remove(event)?;
        if self.state.inert {
            self.record_inert();
            return None;
        }
        for (param, field) in drawn.drafts.remove(event).into_iter().flatten() {
            let text = self.draft(&field, item);
            if !text.is_empty() {
                call.params.insert(param, Value::String(text));
            }
        }
        if let Some(chosen) = chosen.filter(|_| event == "select") {
            call.params
                .insert(drawn.value_name, Value::String(chosen.to_string()));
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
                // A TextArea draws the part suggest only when the node has a suggest (docs/spec/spec-renderer.md#elements-of-a-spec-surface),
                // as the page and mygo register it.
                for suffix in generated_spec_parts(node.kind.as_str()) {
                    if *suffix == "suggest" && node.suggest.is_none() {
                        continue;
                    }
                    names.insert(format!("{}.{}", node.expose, suffix));
                }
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
    found.cloned().unwrap_or(Value::Null) // default: a state pointer that names no member reads null (docs/spec/spec-renderer.md)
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
pub(crate) fn word(value: &Value) -> Option<String> {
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
        .unwrap_or_default(); // default: a node without a kind is refused by the kind check after this one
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
    let object = node.as_object().unwrap_or(&empty); // default: a node that is no object has no members, which the mount refuses
    if let Some(name) = object.keys().find(|name| !MEMBERS.contains(&name.as_str())) {
        return Err(format!("ui {surface}: node at {at} has no member {name}"));
    }
    if let Some(when) = object.get("when") {
        check_test(surface, when, at, &format!("{at}/when"))?;
    }
    let mut values = BTreeMap::new();
    let props = object
        .get("props")
        .and_then(Value::as_object)
        .unwrap_or(&empty); // default: a node without props has no props to check
    for (name, value) in props {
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
        // default: an event without params has no params to check.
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
    let cases = object
        .get("cases")
        .and_then(Value::as_object)
        .unwrap_or(&empty); // default: a node without cases has no cases to check
    for (name, each) in cases {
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
