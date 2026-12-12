// Draws the sections of the set that a sidebar shows (docs/spec/plugins.md#sections).
//
// Each section is a section surface: a view of its plugin whose slot is the body of the section, with the surface id
// <space id>/<sidebar id>/<section id>. The sidebar draws only the frame (headers, tabs, heights); the plugin draws the body.
// This module holds the tab selection and the section collapse for each sidebar.
import { bind } from "./commands.js";
import { clearSlotSurface, setSlotSurface } from "./compositor.js";
import { icon } from "./icons.js";
import { missingGroups, missingText, pluginRowsNow } from "./missing-plugins.js";
import { cardNoticeLine } from "./notice-view.js";
import { hideError, showError } from "./shown-errors.js";
import { hasSection, section } from "./registry.js";
import { hideSectionSurface, showSectionSurface, sectionSurfaceId } from "./section-surfaces.js";
import { mountSurface } from "./surface-modules.js";
import { notificationStore, onTabReports } from "./tab-reports.js";
import * as parts from "./components-sidebar.js";
import * as cardParts from "./components-card.js";

/* Selected tab, collapsed sections and dragged section heights for each sidebar id. */
const choices = new Map();
/* For each drawn set element, its sidebar, set and section items. */
const drawn = new Map();
// The status line of each sidebar container: its footer, its sidebar and its shown text, which core.sidebars reports.
const statuses = new WeakMap();
const listeners = new Set();

const notify = () => { for (const fn of listeners) fn(); };

/** Calls fn when the mount state of a section changes. */
export function onSectionsChange(fn) {
  listeners.add(fn);
}

function choiceOf(sidebar) {
  if (!choices.has(sidebar)) choices.set(sidebar, { tab: null });
  return choices.get(sidebar);
}

export { sectionSurfaceId };

/** The section surfaces that the memory saver unloaded: each has no seat while hidden and no mount until the saver restores it. */
const unloaded = new Set();

/** Gives a section its seat in the plane, without a view: the first commit that holds a hidden section mounts it, or the memory saver unloads it. */
function seat(entry) {
  setSlotSurface(entry.body, entry.surface);
  showSectionSurface(entry.surface.surfaceId);
}

/** Mounts the view of a section once; a hidden section keeps its surface, which the compositor places invisible. */
function mount(entry) {
  if (entry.mount || unloaded.has(entry.surface.surfaceId)) return;
  const surface = entry.surface;
  // The attempt exists before mountSurface runs, because the mount reports its first state before it returns.
  const attempt = entry.mount = {};
  attempt.done = mountSurface(entry.body, surface, {
    onState: (state) => {
      if (entry.mount !== attempt) return;
      entry.phase = state.phase;
      // default: an error that is not an Error is shown as its text.
      entry.error = state.phase === "error" ? state.error?.message ?? String(state.error) : null;
      notify();
    },
  });
  attempt.done.then(() => {
    if (entry.mount !== attempt) return;
    entry.mounted = true;
    notify();
  }, (error) => {
    if (entry.mount !== attempt) return;
    entry.error = error.message;
    // A mount failure is shown through the page error display (docs/spec/plugins.md#sections).
    dispatchEvent(new ErrorEvent("error", { message: `section ${surface.surfaceId}: ${error.message}` }));
    notify();
  });
}

/**
 * Clears the slot of a section whose element the sidebar removes: its section left the set, its sidebar is removed, its card
 * closed or the shown space changed. The next commit no longer holds the surface and releases it, as it releases the surface of a
 * closed tab; a sidebar that draws the section again mounts the surface in its new slot (docs/spec/plugins.md#sections).
 */
function release(entry) {
  entry.mount = null;
  entry.mounted = false;
  entry.error = null;
  clearSlotSurface(entry.body);
  // A section that another drawn set holds keeps its surface: a window sidebar that its switch hides or shows moves its sections
  // between its card and the kept sets, and the commit keeps their views (docs/spec/plugins.md#sections).
  if (drawnEntry(entry.surface.surfaceId)) return;
  // A sidebar that draws the section again holds a new surface, which the memory saver has not unloaded.
  unloaded.delete(entry.surface.surfaceId);
  hideSectionSurface(entry.surface.surfaceId);
}

/** The drawn entry of the section surface, or null for another surface. */
function drawnEntry(surfaceId) {
  for (const record of drawn.values()) {
    const entry = record.entries.find((candidate) => candidate.surface.surfaceId === surfaceId);
    if (entry) return entry;
  }
  return null;
}

/** Whether a drawn set of this window holds the section surface, mounted, hidden or unloaded by the memory saver. */
export function sectionDrawn(surfaceId) {
  return drawnEntry(surfaceId) !== null;
}

/** Mounts the hidden sections among ids, which a drawn placement holds (docs/spec/plugins.md#memory-saver). The other ids are tabs. */
export function mountPlacedSections(ids) {
  for (const id of ids) {
    const entry = drawnEntry(id);
    if (entry) mount(entry);
  }
}

/**
 * The drawn spec sections as candidates of a commit: a spec section is drawn by the page in the body of its section and has no seat in the
 * compositor record, as a spec tab has none, so the commit retains it by this list (docs/spec/spec-renderer.md#seats-without-a-view).
 */
export function drawnSpecSections() {
  return [...drawn.values()].flatMap((record) => record.entries)
    .filter((entry) => entry.surface.composition?.kind === "spec" && !unloaded.has(entry.surface.surfaceId))
    .map((entry) => ({ id: entry.surface.surfaceId, plugin: entry.surface.pluginId, surface: entry.surface }));
}

/** The unloaded section surfaces as candidates of a commit: they have no seat, and the memory saver keeps their state. */
export function unloadedSections() {
  return [...unloaded].map((id) => ({ id, plugin: drawnEntry(id).surface.pluginId, surface: drawnEntry(id).surface }));
}

/**
 * Ends the mounts of the section surfaces among ids, which the placement of the memory saver leaves out, and takes them out of the seats:
 * a seat of a section without a view has nothing to place (docs/spec/plugins.md#memory-saver). The other ids are tabs.
 */
export function unloadSections(ids) {
  for (const id of ids) {
    const entry = drawnEntry(id);
    if (!entry) continue;
    unloaded.add(id);
    delete entry.body.dataset.nativeSurface;
    entry.mount = null;
    entry.mounted = false;
    entry.phase = null;
    entry.error = null;
    notify();
  }
}

/** Mounts a section surface again that the memory saver restores. Another id is a tab. */
export function restoreSection(id) {
  const entry = drawnEntry(id);
  if (!entry) return;
  unloaded.delete(id);
  mount(entry);
}

/** Releases all sections of one set element and clears its record. */
export function clearSet(container) {
  const record = drawn.get(container);
  if (!record) return;
  drawn.delete(container);
  for (const entry of record.entries) release(entry);
  container.replaceChildren();
  delete container.dataset.sidebar;
  delete container.dataset.orientation;
  delete container.dataset.layout;
  delete container.dataset.expose;
  notify();
}

/** Releases the sections of a set element that left the document. */
function sweep() {
  for (const container of [...drawn.keys()]) if (!container.isConnected) clearSet(container);
}

/**
 * Sizes a section by the spec (sidebarSection, whose look sectionHeight writes the rules): an integer height is the height of the body,
 * and a fill section takes the room that the other sections leave, down to the least height with its caption
 * (docs/spec/plugins.md#sections, docs/spec/cases/layout/section-heights.json). The section of the selected tab of a tabs set is a fill
 * section below the tab strip (sidebarSet).
 */
function sizeSection(entry, tabs) {
  const height = tabs ? "fill" : entry.section.height;
  entry.element.dataset.height = String(height);
  if (height === "fill") entry.element.style.removeProperty("--section-height");
  else entry.element.style.setProperty("--section-height", `${height}px`);
}

/**
 * Applies the selected tab to the elements. Every section of the set keeps its surface mounted; the section of an unselected tab is
 * hidden, as an inactive tab is hidden (docs/spec/plugins.md#sections).
 */
function apply(record) {
  const choice = choiceOf(record.sidebar);
  for (const entry of record.entries) {
    const id = entry.section.id;
    if (record.layout === "tabs") {
      const selected = choice.tab === id;
      entry.tab.setAttribute("aria-selected", String(selected));
      entry.element.hidden = !selected;
    }
    sizeSection(entry, record.layout === "tabs");
    seat(entry);
    // The kept set of a hidden window sidebar shows no section: a placement that holds them mounts them (mountPlacedSections).
    const shown = !record.context.hidden && (record.layout === "tabs" ? choice.tab === id : true);
    if (!shown) continue;
    // A shown unloaded section takes its seat again, which gives the memory saver its show.
    if (unloaded.has(entry.surface.surfaceId) && entry.surface.composition?.kind !== "spec") entry.body.dataset.nativeSurface = "view";
    mount(entry);
  }
}

/** The text of a window sidebar of no set, which names where a set is chosen. */
const NO_SET = "세트 없음 — 설정 › 작업 공간에서 고른다";

/**
 * Draws the set set of sidebar sidebar in container. context is {card, surface, orientation, window, plugin, side} of the sidebar.
 * If the set, layout, section list and context are the same, the elements and mounts are kept.
 */
export function drawSet(container, sidebar, set, context, footer = null) {
  if (context.orientation !== "horizontal" && context.orientation !== "vertical") throw new Error("section orientation must be horizontal or vertical");
  const { space } = context;
  if (typeof space !== "string" || !space) throw new Error(`sidebar ${sidebar} draws sections without the space of its layout`);
  // A fixed sidebar place without a set draws no sections, and core.sidebars reports it with a null set and its rectangle
  // (docs/spec/external-sidebars.md#override-context-and-rail-border). Its container names no element, as it holds none.
  if (!context.hidden) reconcileMissing(sidebar, context, set === null ? [] : missingGroups(set.sections, pluginRowsNow()));
  if (footer !== null) paintStatus(container, footer, sidebar, context.statusText);
  if (set === null) {
    const record = drawn.get(container);
    if (record?.set === null && record.sidebar === sidebar) {
      record.context = context;
      return;
    }
    if (record) clearSet(container);
    // A window sidebar of no set shows where a set is chosen in place of its sections (docs/spec/external-sidebars.md#sidebar-head-and-edge).
    if (context.window) container.replaceChildren(parts.sidebarNoSetElement(container.ownerDocument, { text: NO_SET }));
    else container.replaceChildren();
    drawn.set(container, { container, sidebar, key: null, set: null, layout: null, context, entries: [] });
    container.dataset.sidebar = sidebar;
    notify();
    sweep();
    return;
  }
  if (set.layout !== "list" && set.layout !== "tabs") throw new Error(`set ${set.id} layout must be list or tabs`);
  // The sections of a plugin that is not loaded remain in the set but are not drawn; their plugins get one warning notice each, and a tab
  // layout keeps a dimmed tab for each of them in the set order (docs/spec/plugins.md#missing-plugins).
  const order = set.sections.map((id) => (hasSection(id) ? section(id) : id));
  const sections = order.filter((item) => typeof item !== "string");
  const missing = missingGroups(set.sections, pluginRowsNow());
  const choice = choiceOf(sidebar);
  // default: a set without sections has no tab to select (null).
  if (set.layout === "tabs" && !sections.some((s) => s.id === choice.tab)) choice.tab = sections[0]?.id ?? null;
  // Neither the orientation nor the followed surface is part of the key: a change of either keeps the section surfaces, and the
  // section views read the change from core.sidebars (docs/spec/plugins.md#sections).
  const key = JSON.stringify([space, sidebar, set.id, set.title, set.layout, order.map((s) => (typeof s === "string" ? s : s.id)),
    missing.map((g) => [g.id, g.name, g.state, g.latest, g.sections.length]), context.card, context.window === true, context.hidden === true]);
  let record = drawn.get(container);
  if (record?.key !== key) {
    if (record) clearSet(container);
    record = { container, sidebar, key, set: set.id, layout: set.layout, context, entries: [] };
    drawn.set(container, record);
    container.dataset.sidebar = sidebar;
    container.dataset.orientation = context.orientation;
    container.dataset.layout = set.layout;
    container.dataset.expose = "core.sidebar";
    container.dataset.key = sidebar;
    delete container.dataset.html;
    // There is no set title line, and the warning of a missing plugin is a notice of the notification path (reconcileMissing), so the
    // sections start at the top (docs/spec/plugins.md#missing-plugins).
    container.replaceChildren();
    // The set is the column of its strip and its sections, drawn by sidebarSet: a tabs strip at its content height, then the section.
    parts.sidebarSetApply(container, { horizontalList: set.layout === "list" && context.orientation === "horizontal", size: [null, null] });
    let strip = null;
    if (set.layout === "tabs") {
      strip = parts.setTabStrip(sidebar);
      container.append(strip);
    }
    for (const item of order) {
      if (typeof item === "string") {
        // A missing section keeps its tab in the set order, dimmed and struck through, and has no surface and no element to operate.
        if (strip) {
          const tab = parts.sidebarTabElement(document, { name: "core.sidebar.section.tab", label: item, item, missing: true });
          tab.disabled = true;
          strip.append(tab);
        }
        continue;
      }
      const section = item;
      const element = parts.sidebarSectionElement(document, { name: "core.sidebar.section", size: null });
      element.dataset.section = section.id;
      const surfaceId = sectionSurfaceId(space, sidebar, section.id);
      // default: a window sidebar has no card (docs/spec/native-surfaces.md#view-surfaces).
      const start = { id: section.id, sidebar, card: context.card ?? null };
      // The composition is a member of the surface of the section, as environment.js registers a section of a manifest.
      const sectionSurface = section.surface(surfaceId, start);
      const body = parts.setBody({ surfaceId, plugin: section.plugin, name: section.name, composition: sectionSurface.composition });
      const entry = { section, element, header: null, tab: null, body,
        surface: sectionSurface, mount: null, mounted: false, phase: null, error: null };
      // An unloaded section has no seat while it is hidden, also in the set that holds it next (unloadSections).
      if (unloaded.has(surfaceId)) delete entry.body.dataset.nativeSurface;
      const params = { sidebar, section: section.id };
      if (strip) {
        entry.tab = parts.sidebarTabElement(document, { name: "core.sidebar.section.tab", label: section.name, item: `${sidebar}/${section.id}` });
        bind(entry.tab, "core.sidebar.section.select", params);
        strip.append(entry.tab);
        element.append(entry.body);
      } else if (section.caption) {
        // A list section has a caption row only when its manifest declares caption (docs/spec/plugins.md#sections).
        entry.header = parts.setHeader(section.name, `${sidebar}/${section.id}`);
        element.dataset.caption = "";
        element.append(entry.header, entry.body);
      } else {
        element.append(entry.body);
      }
      record.entries.push(entry);
      container.append(element);
    }
    notify();
  } else if (container.dataset.orientation !== context.orientation) {
    container.dataset.orientation = context.orientation;
  }
  record.context = context;
  apply(record);
  // The kept set of a hidden window sidebar names no element: core.sidebars and the elements report the drawn sidebars only.
  if (context.hidden === true) for (const el of [container, ...container.querySelectorAll("[data-expose]")]) delete el.dataset.expose;
  // Nobody operates the kept set, so its controls are inert, and the audit of the workbench does not examine them.
  container.toggleAttribute("inert", context.hidden === true);
  // The sets that left the document release their sections after this set holds its own, so a section that moved here keeps its surface.
  sweep();
}

function recordsOf(sidebar, section) {
  sweep();
  // The drawn set goes first; the kept set of the same sidebar follows the choice with it.
  const records = [...drawn.values()].filter((record) => record.sidebar === sidebar)
    .sort((a, b) => Number(a.context.hidden === true) - Number(b.context.hidden === true));
  if (!records.some((record) => !record.context.hidden)) throw new Error(`no sidebar ${sidebar} is drawn`);
  if (!records[0].entries.some((entry) => entry.section.id === section)) {
    throw new Error(`sidebar ${sidebar} has no section ${section}`);
  }
  return records;
}

/** Selects one section in a sidebar with the tabs layout. */
export function selectSection(sidebar, section) {
  const records = recordsOf(sidebar, section);
  if (records[0].layout !== "tabs") throw new Error(`sidebar ${sidebar} does not use the tabs layout`);
  choiceOf(sidebar).tab = section;
  for (const record of records) apply(record);
  notify();
  choiceListener();
}

/* Function to call when the user selects a tab or collapses a section. The document connects the space save to it. */
let choiceListener = () => {};

/** Calls fn when the user selects a tab or collapses a section. */
export function onChoicesChange(fn) {
  choiceListener = fn;
}

/** Selected tab of each sidebar. The space stores it (docs/spec/projects.md#persistence). */
export const sidebarChoices = () => Object.fromEntries([...choices].map(([sidebar, choice]) => [sidebar, { tab: choice.tab }]));

/** Replaces them with the stored selection and applies it to the drawn sidebars. Called when a space is opened. */
export function restoreSidebarChoices(saved) {
  const restored = new Map();
  for (const [sidebar, entry] of Object.entries(saved)) {
    for (const member of Object.keys(entry)) {
      if (member !== "tab") throw new Error(`sidebar ${sidebar} stores an unknown member: ${member}`);
    }
    restored.set(sidebar, { tab: entry.tab });
  }
  choices.clear();
  for (const [sidebar, choice] of restored) choices.set(sidebar, choice);
  for (const record of drawn.values()) apply(record);
  notify();
}

/** The origin of the notice of a plugin that a sidebar cannot show: one shown notice per sidebar and plugin. */
const missingOrigin = (sidebar, plugin) => `missing-plugin:${sidebar}:${plugin}`;
/** The origins that each sidebar shows, so that a warning which no longer applies is withdrawn. */
const missingOrigins = new Map();
// The error places of the missing plugins of each sidebar that a refused or requires state shows (reconcileMissing).
const missingErrors = new Map();

/**
 * Shows a warning notice for each plugin of the set that is missing, with the sidebar as its source, and withdraws the notices of the
 * plugins that are no longer missing (docs/spec/plugins.md#missing-plugins). A window sidebar's notice has no card.
 */
function reconcileMissing(sidebar, context, groups) {
  const store = notificationStore();
  const card = context.window ? null : context.card ?? null; // default: a window sidebar has no card, as docs/spec/notifications.md states: "null for a window sidebar".
  const next = new Set();
  const errors = new Set();
  for (const group of groups) {
    const line = missingText(group);
    if (line === null) continue;
    // A refused or a requires plugin is an error: the one error path shows its text, and the warning notice does not stand for it.
    if (group.state === "refused" || group.state === "requires") {
      const where = `sidebar ${sidebar} plugin ${group.id}`;
      errors.add(where);
      showError(document, where, line.text);
      continue;
    }
    const origin = missingOrigin(sidebar, group.id);
    next.add(origin);
    store.show({ kind: "warning", title: line.title, text: line.text, source: { kind: "sidebar", sidebar, card, plugin: group.id },
      actions: line.button === null ? [] : [line.button], origin });
  }
  const previous = missingOrigins.get(sidebar);
  if (previous !== undefined) for (const origin of previous) if (!next.has(origin)) store.withdrawOrigin(origin);
  missingOrigins.set(sidebar, next);
  if (missingErrors.has(sidebar)) for (const where of missingErrors.get(sidebar)) if (!errors.has(where)) hideError(document, where);
  missingErrors.set(sidebar, errors);
}

/** Shows the newest notice of the sidebar in its footer, or its text when it has none (docs/spec/notifications.md#sidebar-notice). */
function paintStatus(container, footer, sidebar, text) {
  if (typeof text !== "string" || !text) throw new Error("a sidebar status line needs its text");
  statuses.set(container, { footer, sidebar, text });
  paintFooter(footer, sidebar, text);
}

function paintFooter(footer, sidebar, text) {
  const notice = notificationStore().sidebarLineOf(sidebar);
  // The line stands in sidebarLineHold of the spec, as in mygo and gpuikit (docs/spec/components/sidebar.json).
  const line = footer.querySelector(":scope > .sidebar__line-hold > .notice-line");
  // The line of the same notice stays, so the pointer over it and the focus in it keep holding its timers.
  if (notice !== null && line?.dataset.notice === notice.id) return;
  line?.release();
  footer.replaceChildren();
  // The status line is labelled by what it shows: the status text, or the title of the notice in place of it.
  if (notice === null) {
    footer.title = text;
    footer.setAttribute("aria-label", text);
    footer.append(cardParts.cardStatusTextElement(document, { text }));
    return;
  }
  footer.removeAttribute("title");
  footer.setAttribute("aria-label", notice.base);
  const shown = cardNoticeLine(document, notificationStore(), notice);
  // The notice line of a sidebar is keyed by its sidebar (F2117).
  shown.dataset.key = sidebar;
  footer.append(parts.sidebarLineHoldElement(document));
  footer.lastElementChild.append(shown);
}

// Each store change repaints the footers, so a notice that is shown, merged or withdrawn shows at once.
onTabReports(() => {
  for (const container of document.querySelectorAll(".set[data-sidebar]")) {
    const status = statuses.get(container);
    if (status && status.footer.isConnected) paintFooter(status.footer, status.sidebar, status.text);
  }
});

/** The status fields of a drawn sidebar for core.sidebars: the text, or null while a notice shows, and the notice (id, kind and title). */
function reportedStatus(record) {
  const notice = notificationStore().sidebarLineOf(record.sidebar);
  if (notice !== null) return { status: null, notice: { id: notice.id, kind: notice.kind, title: notice.base } };
  return { status: statuses.get(record.container)?.text ?? null, notice: null }; // default: null when no status text is shown, as docs/spec/external-sidebars.md states: "the shown status text (`status`, null while a notice shows)".
}

/* Whether the window hides its surfaces: while the settings tab is in front, the window draws no sidebar, so core.sidebars reports
   none (docs/spec/plugins.md#sections, docs/spec/settings.md#opening-and-closing). */
let sidebarsHidden = false;

/** Hides the sidebars of the window from core.sidebars, or reports them again; the plane sets it with the hiding of its surfaces. */
export function setSidebarsHidden(hidden) {
  if (typeof hidden !== "boolean") throw new TypeError("hidden must be a boolean");
  sidebarsHidden = hidden;
}

export function sidebarsState() {
  if (sidebarsHidden) return [];
  return [...document.querySelectorAll(".set[data-sidebar]")].map((container) => drawn.get(container)).filter((record) => record && !record.context.hidden)
    .map((record) => {
      // A sidebar without a set has no choice, and its report makes none that the space would store.
      const choice = record.set === null ? null : choiceOf(record.sidebar);
      return {
        sidebar: record.sidebar, set: record.set, layout: record.layout, orientation: record.context.orientation,
        // A card sidebar reports the shown status text, or null while a notice shows, and the notice of its status line; a window sidebar has no status and notice fields.
        ...(record.context.window ? {} : reportedStatus(record)),
        tab: record.layout === "tabs" ? choice.tab : null,
        card: record.context.card, surface: record.context.surface,
        placement: record.context.window ? "window" : "card",
        // default: the context of a card sidebar has no plugin and side of a window sidebar.
        plugin: record.context.plugin ?? null,
        // default: the context of a card sidebar has no plugin and side of a window sidebar.
        side: record.context.side ?? null,
        rect: (() => { const {x,y,width:w,height:h} = record.container.getBoundingClientRect(); return {x,y,w,h}; })(),
        sections: record.entries.map((entry) => ({
          id: entry.section.id, name: entry.section.name,
          // The section surface and the surface that its view follows (docs/spec/plugins.md#sections).
          surfaceId: entry.surface.surfaceId,
          surface: record.context.surface,
          height: entry.section.height,
          mounted: entry.mounted,
          phase: entry.phase,
          error: entry.error,
          // Whether the tab text fits in the tab width. It is true if wrapping or shrinking cuts it off.
          clipped: entry.tab ? entry.tab.scrollWidth > entry.tab.clientWidth || entry.tab.scrollHeight > entry.tab.clientHeight : false,
        })),
      };
    });
}
