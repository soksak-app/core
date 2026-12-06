// The state of the settings tab (docs/spec/settings.md#settings-tab). It lives while the window lives and no file stores it. The pages, the
// controls and the commands of settings-ui.js read and change it through the functions of this module.
import { CATEGORY_LABELS, GLOBAL, defaults, overridden, scopedValue, settingProject, settingProjectRoot } from "./settings.js";
import * as projects from "./projects.js";

/** The page of the tab and its scope. The scope is project only while a project is selected (docs/spec/settings.md#page-head). */
/** The choices of the chips of Browse: All and the plugin categories in the order of categoryLabels (docs/spec/settings.md#browse). */
export const BROWSE_CATEGORIES = ["all", ...Object.keys(CATEGORY_LABELS)];

export const state = {
  page: "look",
  scope: "common",
  /** The text of the menu search. An empty text shows the page. */
  find: "",
  /** The text of the installed-plugin search. */
  query: "",
  /** The filter of Installed: all, active, disabled, updates or problems. */
  filter: "all",
  /** The search text, the switch and the number of catalog rows shown in Browse. */
  browse: { query: "", hideInstalled: false, maker: "all", category: "all", sort: "installs", shown: 30 },
  /** The plugin whose page is shown, or null. */
  plugin: null,
  /** The page that the back link of a plugin page returns to: installed or browse. */
  back: "installed",
  /** The id of the set in edit, or null. */
  editing: null,
  /** The removal that waits for the answer of the person: {kind, id} with kind set or plugin, or null (docs/spec/settings.md#status). */
  confirm: null,
  /** The fields of the accounts group of each plugin, by plugin id: the new account name and kind, and the account in edit (docs/spec/settings.md#plugin-page). */
  accounts: {},
};

/** Whether a project is selected, so that the project scope exists (docs/spec/settings.md#page-head). */
export const projectSelected = () => settingProject() !== null;

/** The title of the selected project, which names the project scope in the labels of the tab. */
export function projectTitle() {
  const id = settingProject();
  const project = projects.all().find((item) => item.id === id);
  if (!project) throw new Error(`the selected project ${id} is not in the project list`);
  return project.title;
}

/** Sets the scope; the project scope falls back to the common scope when no project is selected. */
export function setScope(next) {
  state.scope = next === "project" && projectSelected() ? "project" : "common";
}

/** The value a control of key shows in the current scope: the project value when the project scope applies, otherwise the common value. */
export const shownValue = (key) => scopedValue(key, state.scope);

// The stored state of each declared secret key, as the status core.settings.secret reports it (docs/spec/settings.md#secret-settings).
// A key that no read or command has reached has no state, so its row shows no status.
let secretStates = {};
export function setSecretStates(states) { secretStates = states; }
export function secretStateOf(key) { return Object.hasOwn(secretStates, key) ? secretStates[key] : null; }
// The refusal `not implemented on <os>` of a platform without a keychain, once a keychain call answered it, which disables every secret
// row and replaces its description; null while no call answered it.
let secretRefusalText = null;
export function setSecretRefusal(text) { secretRefusalText = text; }
export const secretRefusal = () => secretRefusalText;

/** Whether the current scope shows a project override of key: the project scope, or the common scope of a project with an override. */
export const isOverridden = (key) => projectSelected() && overridden(key);

/** Whether key is a setting that only the common scope holds (docs/spec/settings.md#scope-of-a-control). */
export const global = (key) => GLOBAL.includes(key);

/** The scope that a write of a control goes to: the scope the tab shows (docs/spec/settings.md#scope-of-a-control). */
export const writeScope = () => state.scope;

/** The folder of the selected project, or null. */
export const projectFolder = () => settingProjectRoot();

/** The default value of key, which a reset of the common scope shows. */
export const defaultOf = (key) => defaults[key];

