// The activities (docs/spec/activity.md): the activity of each tab of a window from the statuses of its plugin that declare activity,
// the highest activity of each card, group card and space of the window, and the record of the activities of the projects of the
// application, which the host holds and the browser runtime holds with createProjectActivities. The shared cases of
// docs/spec/cases/activity.json state them; the Go workbench of packages/workbench-mygo meets the cases of tabs and windows, and the Go
// and the Rust host meet the cases of records.
import { ACTIVITIES } from "@soksak/plugin-api";
import declaration from "./workbench.json" with { type: "json" };
import { declaredIcons } from "./icons.js";
import * as parts from "./components-shell.js";

/** The highest of the activities, or null when none is given. null stands for no activity. */
export function highestActivity(activities) {
  let highest = null;
  for (const activity of activities) {
    if (activity !== null && (highest === null || ACTIVITIES.indexOf(activity) < ACTIVITIES.indexOf(highest))) highest = activity;
  }
  return highest;
}

/**
 * The activity of the tab tab of plugin from the statuses of the plugin that declare activity, each {name, value} with the value that
 * the surface of the tab reports, value absent while the surface has not registered the status: a status whose value is an activity
 * gives it, and null gives none. Returns {activity, error}: error is the text of the first status in the order of statuses whose value
 * is neither an activity nor null, which gives no activity (docs/spec/activity.md#activity-of-a-tab), or null.
 */
export function tabActivity(plugin, tab, statuses) {
  let error = null;
  const activities = statuses.map(({ name, value }) => {
    // default: a status that the surface has not registered gives no activity.
    if (value === undefined || value === null) return null;
    if (ACTIVITIES.includes(value)) return value;
    // default: the first invalid value among the statuses is the error that the tab reports.
    error ??= `${plugin} exposes ${name} on tab ${tab}: activity value ${jsonText(value)} is not one of ${ACTIVITIES.join(", ")}`;
    return null;
  });
  return { activity: highestActivity(activities), error };
}

/**
 * The note of the tab tab of plugin from the statuses of the plugin that declare note, each {name, value} in the order of their
 * declaration with the value that the surface of the tab reports, value absent while the surface has not registered the status
 * (docs/spec/activity.md#note): the first status whose value is not null gives it. Returns {note, error}: note is a text of 1 to 16
 * characters or null, and error is the text of a first value of another form, which gives no note, or null.
 */
export function tabNote(plugin, tab, statuses) {
  // default: a status that the surface has not registered, or that reports null, gives no note, so the next status may give it.
  const first = statuses.find(({ value }) => value !== undefined && value !== null);
  if (first === undefined) return { note: null, error: null };
  const { name, value } = first;
  const length = typeof value === "string" ? [...value].length : 0;
  if (length >= 1 && length <= 16) return { note: value, error: null };
  return { note: null, error: `${plugin} exposes ${name} on tab ${tab}: note value ${jsonText(value)} is not a text of 1 to 16 characters` };
}

/**
 * The activity of the tab tab that holds a background session from the value of the event activity that its sidecar sent
 * (docs/spec/activity.md#activity-of-a-tab): an activity gives it, and null gives none. Returns {activity, error}: error is the text of
 * any other value, which gives no activity, or null.
 */
export function backgroundActivity(sidecar, tab, value) {
  if (value === null || ACTIVITIES.includes(value)) return { activity: value, error: null };
  return { activity: null, error: `${sidecar} reports activity on tab ${tab}: activity value ${jsonText(value)} is not one of ${ACTIVITIES.join(", ")}` };
}

/** The card nodes of the stored tree under node, in tree order (docs/spec/groups.md#storage). */
const cardNodes = (node) => (node.box !== undefined ? cardNodes(node.inner) : node.cut !== undefined ? node.kids.flatMap((kid) => cardNodes(kid.node)) : [node]);

/**
 * The activities of the projects of a window, each {id, spaces} with the stored layout of each space, from the activity of each tab
 * (tabs, by tab id): {spaces, tabs}, where spaces holds for each project the activities of its spaces that the window publishes with
 * projectActivity (docs/spec/activity.md#activity-of-a-card-a-group-card-and-a-space). Each holder is listed only with an activity, and
 * no activity of a project is derived here.
 */
export function windowActivity(projects, tabs) {
  const out = { spaces: {}, tabs: {} };
  for (const project of projects) {
    const spaces = {};
    for (const space of project.spaces) {
      const cards = {};
      const groups = {};
      // The activity of a node of the stored tree is the highest activity of the cards inside it; a box records it as the activity of
      // its group card (docs/spec/groups.md#storage).
      const held = (node) => {
        if (node.box !== undefined) {
          const activity = held(node.inner);
          if (activity !== null) groups[node.box] = activity;
          return activity;
        }
        if (node.cut !== undefined) return highestActivity(node.kids.map((kid) => held(kid.node)));
        // default: a seat card and a window sidebar have null data or no tabs, so they hold no tabs.
        const activity = highestActivity((node.data?.tabs ?? []).map(({ id }) => {
          const value = Object.hasOwn(tabs, id) ? tabs[id] : null;
          if (value !== null) out.tabs[id] = value;
          return value;
        }));
        if (activity !== null) cards[node.card] = activity;
        return activity;
      };
      held(space.layout.state.root);
      const activity = highestActivity(Object.values(cards));
      if (activity !== null) spaces[space.id] = { activity, cards, groups };
    }
    if (Object.keys(spaces).length) out.spaces[project.id] = spaces;
  }
  return out;
}

const PROJECT_ID = /^[a-z0-9-]+$/;

/**
 * codePointOrder compares the texts a and b by their code points. The operator < compares UTF-16 code units, whose order differs from
 * code point order for characters above U+FFFF.
 */
function codePointOrder(a, b) {
  let index = 0;
  while (index < a.length && index < b.length) {
    const left = a.codePointAt(index);
    const right = b.codePointAt(index);
    if (left !== right) return left - right;
    index += left > 0xffff ? 2 : 1;
  }
  return a.length - b.length;
}

/**
 * jsonText returns the JSON text of value with the members of each object in code point order of their names at every level
 * (docs/spec/program-state.md#value). JSON.stringify writes the members in their insertion order with integer-like names first. The
 * maintained writers of sorted JSON, json-stable-stringify and fast-json-stable-stringify, are CommonJS modules, which the page does not
 * load because it loads ES modules only.
 */
function jsonText(value) {
  if (Array.isArray(value)) return `[${value.map(jsonText).join(",")}]`;
  if (value !== null && typeof value === "object") {
    const names = Object.keys(value).sort(codePointOrder);
    return `{${names.map((name) => `${JSON.stringify(name)}:${jsonText(value[name])}`).join(",")}}`;
  }
  return JSON.stringify(value);
}

/**
 * The record of the activities of the projects of the application (docs/spec/activity.md#activity-of-a-project), by project and not by
 * window. publish(window, owner, id, spaces) sets the activities of the spaces of project id that window publishes, where owner is the
 * window that holds the project or null, and throws the text of a refusal; release(id) removes the entry of a released project and
 * end(window) the entries that an ended window published. record() is {revision, projects}; each change raises revision.
 */
export function createProjectActivities() {
  // The entries by project id: the window that published it and the activities of its spaces.
  const entries = new Map();
  let revision = 0;
  const projects = () => {
    const out = {};
    for (const [id, { spaces }] of entries) out[id] = { activity: highestActivity(Object.values(spaces).map((space) => space.activity)), spaces };
    return out;
  };
  const refuse = (at, value) => {
    if (!ACTIVITIES.includes(value)) throw new Error(`${at}: activity ${JSON.stringify(value)} is not one of ${ACTIVITIES.join(", ")}`);
  };
  return {
    publish(window, owner, id, spaces) {
      if (!PROJECT_ID.test(id)) throw new Error("invalid project id");
      if (owner !== window) throw new Error(`project ${id} is not owned by this window`);
      for (const space of Object.keys(spaces).sort(codePointOrder)) {
        const { activity, cards, groups } = spaces[space];
        refuse(`project ${id} space ${space}`, activity);
        for (const card of Object.keys(cards).sort(codePointOrder)) refuse(`project ${id} space ${space} card ${card}`, cards[card]);
        for (const card of Object.keys(groups).sort(codePointOrder)) refuse(`project ${id} space ${space} group ${card}`, groups[card]);
      }
      const held = entries.get(id);
      if (!Object.keys(spaces).length) {
        if (!held) return;
        entries.delete(id);
      } else {
        if (held?.window === window && JSON.stringify(held.spaces) === JSON.stringify(spaces)) return;
        entries.set(id, { window, spaces: structuredClone(spaces) });
      }
      revision += 1;
    },
    release(id) {
      if (entries.delete(id)) revision += 1;
    },
    end(window) {
      let ended = false;
      for (const [id, entry] of entries) {
        if (entry.window !== window) continue;
        entries.delete(id);
        ended = true;
      }
      if (ended) revision += 1;
    },
    record: () => ({ revision, projects: projects() }),
  };
}

/**
 * Follows the statuses that declare activity or note on the surface of each tab of the projects of the window, by a watch of each surface
 * (docs/spec/activity.md#activity-of-a-tab), and publishes the activities of the spaces of each project of the window after each change
 * of them (docs/spec/activity.md#activity-of-a-project).
 *
 *   observe(name, surface, fn)  follows the status name of surface; fn receives each value, null while the surface has not
 *                               registered it, and the function returns {stop, leave}: stop ends it, and leave ends it for a tab
 *                               that left the layouts, whose surface closes (observeSurface of exposure.js)
 *   statuses(plugin)            the names of the statuses of the plugin that declare activity, in the order of its declaration
 *   noteStatuses(plugin)        the names of the statuses of the plugin that declare note, in the order of its declaration
 *   noteFailed(tab, text)       shows the error text of the note values of the tab, or withdraws it with null
 *   projects()                  the projects of the window, each {id, spaces} with the stored layout of each space
 *   changed()                   called after the value of core.activity changed
 *   failed(tab, text)           shows the error text of the activity values of the tab, or withdraws it with null
 *   publish(id, spaces)         publishes the activities of the spaces of the project id, {} when none has an activity
 *   late(tab, status)           records a value of the status of the tab that a watch delivered after its follow ended, which
 *                               changes no state and shows no error (docs/spec/activity.md#activity-of-a-tab)
 *
 *   background()                the activity of each tab that holds a background session, by tab id, which a tab takes while no
 *                               status of its surface gives one (docs/spec/activity.md#activity-of-a-tab)
 *
 * sync() starts and ends the watches after a layout, a project or the plugins changed; refresh() derives the activities again after an
 * activity of a background session changed; state() is {spaces, tabs} of windowActivity; notes() is the note of each tab that has one,
 * by tab id (docs/spec/activity.md#note).
 * A project that leaves the window is not published again: the host removes its entry with its release.
 */
export function createActivity({ observe, statuses, noteStatuses = () => [], programStatus = () => null, background = () => new Map(), projects,
  changed, failed, noteFailed = () => {}, programFailed, publish, late }) {
  // The followed tabs by id: the plugin, each followed status by name with its value and the functions that end its watch, and the
  // program status with its watch (null when the plugin declares none).
  const followed = new Map();
  // The tabs whose error is shown, with its text.
  const errors = new Map();
  // The tabs whose program error is shown, with its text.
  const programErrors = new Map();
  // The tabs whose note error is shown, with its text.
  const noteErrors = new Map();
  // The note of each tab that has one, by tab id (docs/spec/activity.md#note).
  let notes = {};
  let state = { spaces: {}, tabs: {} };
  // The program state of each tab that has one, by tab id (docs/spec/program-state.md#status).
  let programs = {};
  // The published activities of the spaces of each project of the window, as JSON text, by project id.
  const published = new Map();
  let syncing = false;

  function derive() {
    if (syncing) return;
    const tabs = {};
    const programStates = {};
    const noteTexts = {};
    for (const [tab, follow] of followed) {
      const { activity, error } = tabActivity(follow.plugin, tab, [...follow.watches].map(([name, { value }]) => ({ name, value })));
      if (activity !== null) tabs[tab] = activity;
      // default: a tab without a recorded error has the error null.
      if (error !== (errors.get(tab) ?? null)) {
        if (error === null) errors.delete(tab);
        else errors.set(tab, error);
        failed(tab, error);
      }
      const { note, error: noteError } = tabNote(follow.plugin, tab, [...follow.noteWatches].map(([name, { value }]) => ({ name, value })));
      if (note !== null) noteTexts[tab] = note;
      // default: a tab without a recorded note error has the error null.
      if (noteError !== (noteErrors.get(tab) ?? null)) {
        if (noteError === null) noteErrors.delete(tab);
        else noteErrors.set(tab, noteError);
        noteFailed(tab, noteError);
      }
      if (follow.programWatch === null) continue;
      const { program, error: programError } = tabProgram(follow.plugin, follow.program, tab, follow.programWatch.value);
      if (program !== null) programStates[tab] = program;
      // default: a tab without a recorded program error has the error null.
      if (programError !== (programErrors.get(tab) ?? null)) {
        if (programError === null) programErrors.delete(tab);
        else programErrors.set(tab, programError);
        programFailed(tab, programError);
      }
    }
    // A tab of a background session has no mounted surface, so no status gives it an activity; its sidecar reports it.
    for (const [tab, value] of background()) if (!Object.hasOwn(tabs, tab) && value !== null) tabs[tab] = value;
    for (const tab of [...errors.keys()]) {
      if (followed.has(tab)) continue;
      errors.delete(tab);
      failed(tab, null);
    }
    for (const tab of [...noteErrors.keys()]) {
      if (followed.has(tab)) continue;
      noteErrors.delete(tab);
      noteFailed(tab, null);
    }
    for (const tab of [...programErrors.keys()]) {
      if (followed.get(tab)?.programWatch) continue;
      programErrors.delete(tab);
      programFailed(tab, null);
    }
    const held = projects();
    const next = windowActivity(held, tabs);
    const ids = new Set(held.map(({ id }) => id));
    for (const id of [...published.keys()]) if (!ids.has(id)) published.delete(id);
    for (const id of ids) {
      // default: a project without a space with an activity publishes {}, which a project never published leaves unpublished.
      const spaces = next.spaces[id] ?? {};
      const text = JSON.stringify(spaces);
      // default: a project never published counts as published {}, so its first empty publish is skipped.
      if (text === (published.get(id) ?? "{}")) continue;
      published.set(id, text);
      publish(id, spaces);
    }
    const activityChanged = JSON.stringify(next) !== JSON.stringify(state);
    const programChanged = JSON.stringify(programStates) !== JSON.stringify(programs);
    const notesChanged = JSON.stringify(noteTexts) !== JSON.stringify(notes);
    if (!activityChanged && !programChanged && !notesChanged) return;
    notes = noteTexts;
    state = next;
    programs = programStates;
    changed();
  }

  function sync() {
    // The wanted tabs by id: the plugin and the names of its statuses that declare activity.
    const wanted = new Map();
    for (const project of projects()) {
      for (const space of project.spaces) {
        for (const card of cardNodes(space.layout.state.root)) {
          // default: a seat card has null data, so it holds no tabs.
          for (const tab of card.data?.tabs ?? []) {
            const names = statuses(tab.plugin);
            const noteNames = noteStatuses(tab.plugin);
            const program = programStatus(tab.plugin);
            if (names.length || noteNames.length || program !== null) wanted.set(tab.id, { plugin: tab.plugin, names, noteNames, program });
          }
        }
      }
    }
    syncing = true;
    try {
      for (const [tab, follow] of [...followed]) {
        const want = wanted.get(tab);
        if (want?.plugin === follow.plugin && want.names.join("\n") === [...follow.watches.keys()].join("\n") &&
          want.noteNames.join("\n") === [...follow.noteWatches.keys()].join("\n") &&
          want.program === follow.program) continue;
        followed.delete(tab);
        // default: a tab that left the layouts ends with its surface, and a tab that stays releases the watches it no longer follows.
        const end = want === undefined ? "leave" : "stop";
        for (const watch of [...follow.watches.values(), ...follow.noteWatches.values()]) watch.end[end]();
        follow.programWatch?.end[end]();
      }
      for (const [tab, { plugin, names, noteNames, program }] of wanted) {
        if (followed.has(tab)) continue;
        const follow = { plugin, watches: new Map(), noteWatches: new Map(), program, programWatch: null };
        followed.set(tab, follow);
        for (const name of noteNames) {
          const watch = { value: null, end: null };
          follow.noteWatches.set(name, watch);
          watch.end = observe(name, tab, (value) => {
            if (followed.get(tab) !== follow) return late(tab, name);
            // A surface that has not registered the status gives null, which gives no note.
            watch.value = value;
            derive();
          });
        }
        for (const name of names) {
          const watch = { value: null, end: null };
          follow.watches.set(name, watch);
          watch.end = observe(name, tab, (value) => {
            // A value that crossed the end of its follow is late: the tab left, or its plugin changed what it declares.
            if (followed.get(tab) !== follow) return late(tab, name);
            // A surface that has not registered the status gives null, which gives no activity.
            watch.value = value;
            derive();
          });
        }
        if (program !== null) {
          // A surface that has not registered the program status gives null, which gives no program state.
          const watch = { value: null, end: null };
          follow.programWatch = watch;
          watch.end = observe(program, tab, (value) => {
            if (followed.get(tab) !== follow) return late(tab, program);
            watch.value = value;
            derive();
          });
        }
      }
    } finally {
      syncing = false;
    }
    derive();
  }

  return { sync, refresh: derive, state: () => state, programs: () => programs, notes: () => notes };
}

/** The program states of a tab, from the first to the last (docs/spec/program-state.md#value). */
export const PROGRAM_STATES = Object.freeze(["idle", "working", "blocked"]);

/**
 * The program state of the tab tab from the value that its surface reports for the program status of plugin: an object whose only
 * members are state, one of the program states, pid, a positive integer or null, and app, a text of 1 to 64 characters or null, gives
 * {state, pid, app}, and null gives none
 * (docs/spec/program-state.md#value). Returns {program, error}: error is the text of any other value, which gives no program state, or null.
 */
export function tabProgram(plugin, status, tab, value) {
  const { program, problem } = programValue(value);
  return { program, error: problem === null ? null : `${plugin} exposes ${status} on tab ${tab}: ${problem}` };
}

/**
 * Checks a program state value (docs/spec/program-state.md#value): {program, problem}, where program is {state, pid, app} or null, and
 * problem is null for a valid value and otherwise the text after the source of the error. A background session reports the same value
 * (docs/spec/program-state.md#background-sessions).
 */
export function programValue(value) {
  // default: a surface that has not registered the status reports null, which gives no program state.
  if (value === null) return { program: null, problem: null };
  const keys = typeof value === "object" && !Array.isArray(value) ? Object.keys(value).sort() : [];
  const pidValid = value?.pid === null || (Number.isInteger(value?.pid) && value.pid > 0);
  const appValid = value?.app === null || (typeof value?.app === "string" && [...value.app].length >= 1 && [...value.app].length <= 64);
  if (keys.length === 3 && keys[0] === "app" && keys[1] === "pid" && keys[2] === "state" && PROGRAM_STATES.includes(value.state) && pidValid &&
    appValid) {
    return { program: { state: value.state, pid: value.pid, app: value.app }, problem: null };
  }
  return {
    program: null,
    problem: `program value ${jsonText(value)} is not null or an object with only the members state, pid and app, where state is one of ${PROGRAM_STATES.join(", ")}, pid is a positive integer or null and app is a text of 1 to 64 characters or null`,
  };
}

/**
 * Keeps the icon of activity in holder immediately before the element before (docs/spec/activity.md#drawing): an image with the
 * element name expose and the declared name of the activity as its label and tooltip, and none when activity is null. An unchanged
 * activity keeps the drawn icon.
 */
export function drawActivity(holder, before, activity, expose) {
  let icon = holder.querySelector(":scope > .activity");
  if (activity === null) {
    icon?.remove();
    return;
  }
  if (!icon) {
    icon = parts.activityIcon(expose);
  }
  if (icon.nextElementSibling !== before) holder.insertBefore(icon, before);
  if (icon.dataset.activity === activity) return;
  const name = declaration.activities[activity];
  icon.dataset.activity = activity;
  icon.setAttribute("aria-label", name);
  icon.title = name;
  parts.activityGlyph(icon, declaredIcons[`activity-${activity}`]);
}
