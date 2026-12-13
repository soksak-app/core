// The host of the spec surfaces of the page (docs/spec/plugin-ui.md#messages, docs/spec/spec-renderer.md), the structure of spec_host.go
// of mygo: the table of the mounted spec surfaces, the view calls ui.* of the services, one frame of each surface before the page draws
// and the record of its presentation at the frame after, the dispatcher of the generated kinds, the presses and commits of their
// elements, which run on the service of the plugin, and the one timer of the host that draws the elapsed texts again at the next change
// of a label.
import { SpecDispatcher, SpecSurface, specElapsedLabel, specLoadOf } from "./spec-surface.js";
import { generatedSpecKinds } from "./spec-kinds.js";
import { cardSpecSurfaceElement } from "./components-card.js";
import { REGIONS } from "./regions.js";
import { specLayoutEngine, specDrawnBoxes, specPlace } from "./spec-place.js";

/** Runs run each time the size of el changes, and returns what stops it: a ResizeObserver of the window of el. */
function defaultResized(el, run) {
  const observer = new el.ownerDocument.defaultView.ResizeObserver(run);
  observer.observe(el);
  return () => observer.disconnect();
}

/** The focused element inside root by its name and key, with its selection, or null. */
function focusIn(root) {
  const focused = root.ownerDocument.activeElement;
  if (!root.contains(focused) || focused.dataset.expose === undefined) return null;
  // default: an element that holds no text has no selection.
  return { expose: focused.dataset.expose, key: focused.dataset.key, from: focused.selectionStart ?? null, to: focused.selectionEnd ?? null };
}

/** Gives the focus and the selection of kept, read by focusIn, to the same element of root, where the person left them. */
function refocus(root, kept) {
  if (kept === null) return;
  const again = [...root.querySelectorAll("[data-expose]")].find((el) => el.dataset.expose === kept.expose && el.dataset.key === kept.key);
  again?.focus();
  if (kept.from !== null && typeof again?.setSelectionRange === "function") again.setSelectionRange(kept.from, kept.to);
}

/** The view calls of the protocol that a service makes. */
export const SPEC_CALLS = new Set(["ui.on", "ui.state", "ui.patch", "ui.rows.reply", "ui.scroll"]);

/**
 * Creates the host of the spec surfaces of a window. requestFrame(run) runs run before the next frame of the page; emit(level, event,
 * fields) records an event; report(text) shows an error of drawing; showError(place, text) shows the error display; runUI(command,
 * params, owner, caller, marks) runs a command of the plugin owner on its service with the caller surface and the marks ui. now() is the
 * clock of the frame in milliseconds, and after(ms, run) runs run once after ms and returns what cancels it: the one timer of the host,
 * which an ElapsedText needs (docs/spec/spec-renderer.md#generic-kinds). layout() gives the layout engine that places the drawn nodes
 * (spec-place.js), and resized(el, run) runs run each time the size of el changes and returns what stops it. attach(el, command, params)
 * connects an element of a region to the command of its event. runCore(command, params) runs a
 * command of core, which the events of a region of the workbench name.
 */
export function createSpecHost({ requestFrame, emit, report, showError, runUI, loaded = () => {}, now = () => Date.now(), after = defaultAfter, layout = specLayoutEngine, resized = defaultResized, runCore, attach }) {
  const surfaces = new Map();
  // The entries of core.ui.load, read once per frame (docs/spec/plugin-ui.md#load).
  let lastLoad = [];
  // The push of the ui.on subscription of the service of each plugin.
  const subscribed = new Map();
  // The surfaces that a frame drew since the last record of presentation.
  const drawn = new Set();
  let asked = false;
  const dispatcher = new SpecDispatcher("page", report, generatedSpecKinds());
  // The clock of the frame, read once per frame, and the one timer of the host {at, cancel}: armed at the earliest next change of the label
  // of an elapsed text that a surface drew, none while no surface drew an elapsed text of a start.
  let frameNow = now();
  let ticking = null;
  // The layout engine of the spec surfaces (spec-place.js), loaded once; a surface drawn before it is ready is placed when it is.
  let solver = null;
  layout().then((engine) => {
    solver = engine;
    for (const entry of surfaces.values()) place(entry);
  // default: a rejection that is no Error is reported as it is.
  }, (error) => report(`the layout engine of spec surfaces: ${error?.message ?? error}`));

  /** Places the drawn nodes of entry at the rects of the engine, and places them again when the size of its root changes. */
  function place(entry) {
    // A root outside the document has no size; the first size of its place places it.
    if (solver === null || entry.boxes === undefined || !entry.root.isConnected) return;
    entry.placement = specPlace(solver, entry.root, entry.surface.tree(), entry.boxes, { content: entry.region });
    const { error } = entry.placement.answer;
    if (error !== undefined) report(`ui ${entry.id}: ${error}`);
  }

  /** The entries of the surfaces of plugins: the elements of a region of the workbench are elements of core, which its own tables answer. */
  const pluginEntries = () => [...surfaces.values()].filter((entry) => !entry.region);

  const schedule = () => {
    if (asked) return;
    asked = true;
    requestFrame(frame);
  };

  const mountedData = (entry) => ({ surface: entry.id, ui: entry.ui, start: entry.start, revision: entry.surface.revision });

  /** The context of the renderer for the nodes of the entry: its reports, presses, selects, drafts and commits. */
  const contextOf = (entry) => ({
    report,
    press: (node) => running(entry, node, "press", entry.surface.pressDrawn(node, "press")),
    select: (node, value) => running(entry, node, "select", entry.surface.pressDrawn(node, "select", value)),
    draft: (node, value) => entry.surface.setDraft(node.expose, node.item, value),
    commit: (node, trigger, composing) => committing(entry, node, trigger, entry.surface.commit(node.expose, node.item, trigger, composing)),
    // An Enter of no modifier commits the draft, unless a composition or the open suggestion list takes it.
    key: (node, key, composing) => committing(entry, node, "enter", entry.surface.commitKey(node.expose, node.item, key, composing, false)),
    // The label of an elapsed text at the clock of the frame; the entry keeps the earliest next change of its labels.
    // The box of each drawn node by its path, which the layout engine places (spec-place.js), and the work that places them again.
    boxes: entry.boxes,
    place: () => place(entry),
    // The events of a region are commands of core, so its elements are connected as the other elements of the workbench are.
    ...(entry.region ? { attach } : {}),
    clock: (node) => {
      const { text, next } = specElapsedLabel(node, frameNow);
      if (next !== null && (entry.next === null || next < entry.next)) entry.next = next;
      return text;
    },
    // The suggestion list of a text widget (docs/spec/spec-renderer.md#generic-kinds): its rows at the caret, its keys, a press and a
    // move of the pointer on a row, and the elements of the drawn nodes of a row. A chosen row runs the command of the suggest; the
    // promise gives the caret of its answer {text, caret}, which set the draft, or null.
    draftOf: (node) => entry.surface.draft(node.expose, node.item),
    suggestions: (node, caret) => entry.surface.suggestions(node.expose, node.item, caret),
    suggestKey: (node, key, caret) => suggesting(entry, node, entry.surface.suggestKey(node.expose, node.item, key, caret)),
    suggestPick: (node, key, caret) => suggesting(entry, node, entry.surface.suggestPick(node.expose, node.item, key, caret)),
    suggestMark: (node, key, caret) => entry.surface.suggestMark(node.expose, node.item, key, caret),
    // The rows of a suggestion list stand in the list over the surface, out of its tree, so the engine does not place them.
    drawRows: (nodes) => dispatcher.draw(entry.root.ownerDocument, entry.id, nodes, { ...contextOf(entry), boxes: undefined }),
    // A drawn List (docs/spec/spec-renderer.md#windowed-lists): its kept scroll, the report of its view, the work that waits for the tree
    // to be placed, and the ui.scroll of the service that it takes.
    // The kept list holds the measured height of each row by its key and the key of each drawn index (docs/spec/spec-renderer.md#windowed-lists).
    listKept: (node) => {
      if (!entry.lists.has(node.list.id)) entry.lists.set(node.list.id, { row: 0, top: 0, atEnd: true, heights: new Map(), keys: new Map() });
      return entry.lists.get(node.list.id);
    },
    listView: (node, view, top) => {
      const kept = entry.lists.get(node.list.id);
      // default: a list never scrolled before starts at row 0.
      entry.lists.set(node.list.id, { ...kept, row: view.row > 0 ? view.row : kept?.row ?? 0, top, atEnd: view.atEnd });
      entry.surface.view(node.list.id, view.first, view.visible);
      if (entry.surface.dirty) schedule();
    },
    listDrawn: (node, placed) => {
      if (entry.placed === null) placed();
      else entry.placed.set(node.list.id, placed);
    },
    scrollRequest: (node) => entry.surface.scrollRequest(node.list.id),
  });

  /**
   * Arms the one timer of the host at the earliest next change of a label that a surface drew, keeps it when it is armed at that time,
   * and cancels it when no surface drew an elapsed text of a start. Its run marks each surface of a label that changed and asks for a frame.
   */
  function tick() {
    const nexts = [...surfaces.values()].map((entry) => entry.next).filter((next) => next !== null);
    const at = nexts.length === 0 ? null : Math.min(...nexts);
    // default: no ticking clock compares as null, so any due clock starts one.
    if ((ticking?.at ?? null) === at) return;
    ticking?.cancel();
    ticking = null;
    if (at === null) return;
    const armed = { at, cancel: null };
    armed.cancel = after(Math.max(0, at - now()), () => {
      if (ticking !== armed) return;
      ticking = null;
      const time = now();
      for (const entry of surfaces.values()) {
        if (entry.next !== null && entry.next <= time) entry.redraw = true;
      }
      schedule();
    });
    ticking = armed;
  }

  /** Runs the suggestion call of the text widget of node; the promise gives the caret of the answer that set the draft, or null. */
  function suggesting(entry, node, call) {
    if (call === null) return null;
    return Promise.resolve(runUI(call.command, call.params, entry.plugin, entry.id, { surface: entry.id, revision: call.revision }))
      .then((answer) => entry.surface.suggested(node.expose, node.item, answer), (error) => {
        // default: a thrown value that is no Error is reported as itself.
        report(`${call.command}: ${error?.message ?? error}`);
        return null;
      });
  }

  /**
   * Runs the commit call of the text widget of node on trigger, and clears its draft when a command of Enter succeeded, since Enter sends
   * the text; a blur and an input keep it. Tells whether a call ran.
   */
  function committing(entry, node, trigger, call) {
    if (call === null) return false;
    runEvent(entry, call).then((ran) => {
      if (!ran || trigger !== "enter") return;
      entry.surface.committed(node.expose, node.item);
      entry.redraw = true;
      schedule();
    });
    return true;
  }

  /** Follows the size and the compositions of the root of entry. */
  function follow(entry) {
    // A root of a new size, as a card that resizes, places its tree again; a leaf of a new size, as a field that grows with its text,
    // too.
    entry.unresize = resized(entry.root, () => place(entry));
    entry.root.addEventListener("compositionstart", () => { entry.composing = true; });
    entry.root.addEventListener("compositionend", () => {
      entry.composing = false;
      if (entry.redraw) schedule();
    });
  }

  /** Runs call, the event of node, and clears the drafts that it read when the command succeeded, as a commit clears its own. */
  function running(entry, node, event, call) {
    runEvent(entry, call).then((ran) => {
      // default: an event that reads no draft names none.
      if (!ran || node.drafts?.[event] === undefined) return;
      entry.surface.eventRan(node, event);
      entry.redraw = true;
      schedule();
    });
  }

  /** Runs call of the entry on the service of its plugin, with the surface as caller and ui {surface, revision}; tells whether it ran. */
  function runEvent(entry, call) {
    if (call === null) return Promise.resolve(false);
    const run = entry.region ? runCore(call.command, call.params)
      : runUI(call.command, call.params, entry.plugin, entry.id, { surface: entry.id, revision: call.revision });
    return Promise.resolve(run).then(() => true, (error) => {
        // default: a thrown value that is no Error is reported as itself.
        report(`${call.command}: ${error?.message ?? error}`);
        return false;
      });
  }

  /** Draws the tree of entry into its root again; the focused element of a name and a key keeps the focus. */
  function draw(entry) {
    const doc = entry.root.ownerDocument;
    const kept = focusIn(entry.root);
    entry.next = null;
    entry.placed = new Map();
    entry.boxes = new Map();
    entry.root.replaceChildren(...dispatcher.draw(doc, entry.id, entry.surface.tree(), contextOf(entry)));
    place(entry);
    // Each drawn list scrolls and reports its view once the tree is placed; a list that this draw left out forgets its view.
    const placed = entry.placed;
    entry.placed = null;
    for (const list of entry.lists.keys()) {
      if (!placed.has(list)) {
        entry.lists.delete(list);
        entry.surface.unview(list);
      }
    }
    for (const [list, work] of placed) {
      if (!entry.lists.has(list)) entry.lists.set(list, { row: 0, top: 0, atEnd: true });
      work();
    }
    refocus(entry.root, kept);
    for (const problem of entry.surface.problems()) report(problem);
    drawn.add(entry.id);
  }

  /** Records the presented frame of each surface that the last frame drew, then applies the messages of each surface and draws it. */
  function frame() {
    asked = false;
    frameNow = now();
    for (const id of drawn) surfaces.get(id)?.surface.presented();
    drawn.clear();
    for (const entry of surfaces.values()) {
      const before = entry.surface.builds;
      const result = entry.surface.frame();
      // silent: a plugin that did not subscribe takes no ui.scrolled event.
      for (const scrolled of result.scrolled) subscribed.get(entry.plugin)?.("ui.scrolled", scrolled);
      // silent: a plugin that did not subscribe takes no ui.rows event.
      for (const rows of result.rows) subscribed.get(entry.plugin)?.("ui.rows", rows);
      entry.surface.tree();
      if (result.applied || entry.surface.builds !== before || entry.redraw) {
        // A draw replaces the fields, which would end a composition of the input method: the draw waits for its end.
        entry.redraw = entry.composing;
        if (entry.composing) continue;
        draw(entry);
      }
    }
    // The load changes at most once per frame; each process of the load is the service of its plugin.
    lastLoad = specLoadOf(pluginEntries().map((entry) => entry.surface), (surface) => surface.plugin, performance.now());
    loaded();
    tick();
    // The frame after a draw records its presentation.
    if (drawn.size > 0) schedule();
  }

  return {
    /** Whether the surface id is a mounted spec surface. */
    mounted: (id) => surfaces.has(id),

    /**
     * Mounts the spec surface {surfaceId, pluginId, ui, spec, start, maxBytes} into slot and sends ui.mounted to a subscribed service. A
     * spec that the renderer refuses throws its error and mounts nothing.
     */
    mount(slot, { surfaceId, pluginId, ui, spec, start = null, maxBytes }) {
      if (surfaces.has(surfaceId)) return surfaces.get(surfaceId).root;
      const surface = new SpecSurface(pluginId, surfaceId, spec, { maxBytes, events: { emit } });
      const root = cardSpecSurfaceElement(slot.ownerDocument);
      root.dataset.surface = surfaceId;
      slot.append(root);
      // next is the earliest next change of its elapsed labels; lists holds the kept scroll of each drawn list {row, top, atEnd}, and placed the work of each list of the draw under way.
      const entry = { id: surfaceId, plugin: pluginId, ui, start, surface, root, region: false, redraw: false, composing: false, lists: new Map(), placed: null, next: null, boxes: undefined, placement: null };
      follow(entry);
      surfaces.set(surfaceId, entry);
      // silent: a plugin that did not subscribe takes no ui.mounted event.
      subscribed.get(pluginId)?.("ui.mounted", mountedData(entry));
      return root;
    },

    /**
     * The root of the region name of the workbench (docs/spec/spec-renderer.md#regions-of-the-workbench) under id, drawn from state, the
     * value that the workbench gives it: the first call draws it, a later call gives a new state and returns the same root, which keeps the
     * typed texts and the focus. Its events run commands of core, and its height is the height of its content.
     */
    region(doc, id, name, state) {
      let entry = surfaces.get(id);
      if (entry === undefined) {
        if (REGIONS[name] === undefined) throw new Error(`the workbench has no region ${name}`);
        const root = cardSpecSurfaceElement(doc);
        entry = { id, plugin: "core", ui: name, start: null, surface: new SpecSurface("core", id, REGIONS[name], { events: { emit } }), root, region: true,
          redraw: false, composing: false, lists: new Map(), placed: null, next: null, boxes: undefined, given: null, revision: 0 };
        follow(entry);
        surfaces.set(id, entry);
      }
      const given = JSON.stringify(state);
      if (given !== entry.given) {
        entry.given = given;
        entry.surface.offer("ui.state", { surface: id, revision: ++entry.revision, state, lists: {} }, (_reply, error) => {
          if (error) report(error.message);
        });
        // The region draws its state in the same turn, so a page that is built again shows no empty frame.
        entry.surface.frame();
        if (entry.composing) entry.redraw = true;
        else draw(entry);
      }
      // A page that is built again takes the root out of the document and puts it back, which takes the focus from its field.
      const kept = focusIn(entry.root);
      if (kept !== null) {
        queueMicrotask(() => {
          if (entry.root.isConnected && focusIn(entry.root) === null) refocus(entry.root, kept);
        });
      }
      return entry.root;
    },

    /** Forgets the spec surface id, removes its tree and sends ui.unmounted to a subscribed service. */
    unmount(id) {
      const entry = surfaces.get(id);
      if (entry === undefined) return;
      surfaces.delete(id);
      drawn.delete(id);
      entry.unresize();
      entry.root.remove();
      tick();
      // silent: a plugin that did not subscribe takes no ui.unmounted event.
      subscribed.get(entry.plugin)?.("ui.unmounted", { surface: id });
    },

    /**
     * Serves the view call command of the plugin's view, a service when service, and returns undefined for a call that is not one of the
     * protocol. ui.on subscribes push(event, data) and answers null; a message waits for the next frame of its surface, which answers it.
     */
    call(command, params, plugin, service, push) {
      if (!SPEC_CALLS.has(command)) return undefined;
      if (!service) return Promise.reject(new Error(`view call ${command} is served only to a service`));
      if (command === "ui.on") {
        subscribed.set(plugin, push);
        for (const id of [...surfaces.keys()].sort()) {
          const entry = surfaces.get(id);
          if (entry.plugin === plugin) push("ui.mounted", mountedData(entry));
        }
        return null;
      }
      if (params === null || typeof params !== "object" || typeof params.surface !== "string" || params.surface === "") {
        return Promise.reject(new Error(`view call ${command} params must name a surface`));
      }
      const entry = surfaces.get(params.surface);
      if (entry === undefined || entry.plugin !== plugin) return Promise.reject(new Error(`ui ${params.surface}: not a mounted spec surface of ${plugin}`));
      // A scroll applies to the drawn list at once and is drawn at the next frame (docs/spec/plugin-ui.md#messages).
      if (command === "ui.scroll") {
        const fields = Object.keys(params);
        if (fields.length !== 3 || typeof params.list !== "string" || typeof params.to !== "string") {
          return Promise.reject(new Error("view call ui.scroll params must be {surface, list, to} with to start or end"));
        }
        try {
          entry.surface.scroll(params.list, params.to);
        } catch (error) {
          return Promise.reject(error);
        }
        schedule();
        return Promise.resolve(null);
      }
      return new Promise((resolve, reject) => {
        entry.surface.offer(command, params, (reply, error) => (error ? reject(error) : resolve(reply)));
        schedule();
      });
    },

    /** Makes the spec surfaces of plugin inert when its service ended, and shows the error of the protocol once. */
    serviceEnded(plugin) {
      subscribed.delete(plugin);
      let shown = false;
      for (const entry of surfaces.values()) {
        if (entry.plugin !== plugin || entry.surface.inert) continue;
        const { place, text } = entry.surface.serviceEnded();
        entry.redraw = true;
        if (!shown) {
          shown = true;
          showError(place, text);
        }
      }
      if (shown) schedule();
    },

    /** Whether a mounted spec surface declares the element name. */
    declares: (name) => pluginEntries().some((entry) => entry.surface.elements().includes(name)),

    /**
     * The drawn elements of the element name on the mounted spec surface surface, or on the first mounted surface that declares the name
     * when surface is undefined: {surface, plugin, inert, elements}, or null when no such surface declares it. Core answers the element
     * requests of a spec surface from them (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
     */
    elementsOf(name, surface) {
      const entry = surface === undefined
        ? pluginEntries().find((each) => each.surface.elements().includes(name))
        : surfaces.get(surface);
      if (entry === undefined || !entry.surface.elements().includes(name)) return null;
      return { surface: entry.id, plugin: entry.plugin, inert: entry.surface.inert, elements: [...entry.root.querySelectorAll(`[data-expose="${name}"]`)] };
    },

    /** The element names of each mounted spec surface: one group per surface. */
    groups: () => Object.fromEntries(pluginEntries().map((entry) => [entry.id, entry.surface.elements()])),

    /** Runs the event of the element name in the row item, with params given by the drawn part, and tells whether name is one. */
    press(name, item, params) {
      const entry = pluginEntries().find((each) => each.surface.elements().includes(name));
      if (entry === undefined) return false;
      // default: a widget with no press handler runs its select handler instead.
      const call = entry.surface.press(name, item, "press") ?? entry.surface.press(name, item, "select");
      // The params that the drawn part gives stand over those of the slot, which hold the drafts that the surface read.
      if (call !== null) runEvent(entry, params && typeof params === "object" ? { ...call, params: { ...call.params, ...params } } : call);
      return true;
    },

    /** Sets the draft of the text widget name in the row item, as core.ui.field.set does. */
    setDraft(name, item, value) {
      const entry = pluginEntries().find((each) => each.surface.elements().includes(name));
      entry?.surface.setDraft(name, item, value);
      if (entry !== undefined) schedule();
    },

    /**
     * Runs core.ui.field.set: sets the draft of the drawn text field name in the row item of the mounted surface id and draws again. It
     * returns null, or the refusal {inert, message}: inert for an inert surface, else a surface that is not mounted or a name that is no
     * drawn text field of it (docs/spec/spec-renderer.md#local-input).
     */
    fieldSet(id, name, item, value) {
      const entry = surfaces.get(id);
      if (entry === undefined) return { inert: false, message: `ui ${id}: not a mounted spec surface` };
      if (entry.surface.inert) return { inert: true, message: `element ${name} of ${id} is inert: the service of ${entry.plugin} is not running` };
      try {
        entry.surface.setField(name, item, value);
      } catch (error) {
        return { inert: false, message: error.message };
      }
      schedule();
      return null;
    },

    /** The draft of the text widget name in the row item, the empty text for a name of no spec surface. */
    draft(name, item) {
      const entry = pluginEntries().find((each) => each.surface.elements().includes(name));
      // default: an unmounted surface or a widget without a draft has the empty draft.
      return entry?.surface.draft(name, item) ?? "";
    },

    /** Commits the draft of the text widget name in the row item on trigger, and tells whether name is an element of a spec surface. */
    commit(name, item, trigger, composing) {
      const entry = pluginEntries().find((each) => each.surface.elements().includes(name));
      if (entry === undefined) return false;
      committing(entry, { expose: name, item }, trigger, entry.surface.commit(name, item, trigger, composing));
      return true;
    },

    /** Records the visible rows of the list of the mounted surface id that its drawer draws, and draws again when they changed. */
    view(id, list, first, visible) {
      const entry = surfaces.get(id);
      if (entry === undefined) return;
      entry.surface.view(list, first, visible);
      if (entry.surface.dirty) schedule();
    },

    /** Forgets the view of the list of the mounted surface id, which its drawer no longer draws. */
    unview(id, list) {
      surfaces.get(id)?.surface.unview(list);
    },

    /** Takes the scroll that the service asked for the list of the mounted surface id: "start", "end" or "". */
    // default: an unmounted surface asks no scroll, the empty request.
    scrollRequest: (id, list) => surfaces.get(id)?.surface.scrollRequest(list) ?? "",

    /** The load of the plugins of the mounted spec surfaces, the entries of core.ui.load. */
    load: () => lastLoad,

    /** The last placement of each drawn spec surface by the layout engine, the surfaces of core.ui.layout, ordered by surface. */
    layout: () => [...surfaces.keys()].sort().map((id) => surfaces.get(id)).filter((entry) => entry.placement !== null)
      .map((entry) => ({ surface: entry.id, ...entry.placement, drawn: specDrawnBoxes(entry.root, entry.boxes) })),
  };
}

/** Runs run once after ms and returns what cancels it. */
function defaultAfter(ms, run) {
  // timer clock elapsed text label: the label of an ElapsedText changes with time alone, so the next change of a drawn label is the event.
  const timer = setTimeout(run, ms);
  return () => clearTimeout(timer);
}
