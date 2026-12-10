// The components of the project home (docs/spec/projects.md#project-home). Each object of the home is drawn here once, and home.js
// composes these components. A component carries its element name and runs its declared command through the shared binder (commands.js).
import { controlsSearchKeyElement, controlsSearchKeyTextElement } from "./components-form.js";
import { designIcon, homeIcon, iconMarkup } from "./icons.js";
import { shortcutText } from "./settings-components.js";

// generated:begin homeSearchBox by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the box of the project home search: the search icon, the field and the key hint in one frame of the launcher, a group labelled by label in the document doc and returns it. */
export function homeSearchBoxElement(doc, { name, label = "" } = {}) {
  return homeSearchBoxApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of homeSearchBox on root, an element that the caller holds, and returns root. */
export function homeSearchBoxApply(root, { name, label = "" } = {}) {
  root.className = "home__search";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end homeSearchBox

// generated:begin homeSearchIcon by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the search icon at the start of the project home search in the document doc: icon is the markup of the declared icon search at the stroke home. */
export function homeSearchIconElement(doc, { icon }) {
  const el = doc.createElement("span");
  el.className = "home__search-icon";
  el.setAttribute("aria-hidden", "true");
  el.innerHTML = icon;
  return el;
}
// generated:end homeSearchIcon

// generated:begin homeSearchField by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the text of the project home search, bare in its box between the icon and the key hint in the document doc, showing now, exposed as the element name. */
export function homeSearchFieldElement(doc, { name, now = "", placeholder = null, label = null } = {}) {
  const el = doc.createElement("input");
  el.className = "home__search-input";
  el.type = "text";
  el.dataset.expose = name;
  el.spellcheck = false;
  el.autocomplete = "off";
  if (label !== null) el.setAttribute("aria-label", label);
  if (placeholder !== null) el.placeholder = placeholder;
  el.value = now;
  return el;
}
// generated:end homeSearchField

// generated:begin homeScreen by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the screen of the project home on bg1, which scrolls the launcher in the document doc and returns it. */
export function homeScreenElement(doc) {
  return homeScreenApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeScreen on root, an element that the caller holds, and returns root. */
export function homeScreenApply(root) {
  root.className = "home-screen";
  return root;
}
// generated:end homeScreen
// generated:begin homePad by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the column that centres the launcher inside the home padding in the document doc and returns it. */
export function homePadElement(doc) {
  return homePadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homePad on root, an element that the caller holds, and returns root. */
export function homePadApply(root) {
  root.className = "home";
  return root;
}
// generated:end homePad
// generated:begin homePanel by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the launcher column of the home width, whose parts stand u-6 apart in the document doc and returns it. */
export function homePanelElement(doc) {
  return homePanelApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homePanel on root, an element that the caller holds, and returns root. */
export function homePanelApply(root) {
  root.className = "home__panel";
  return root;
}
// generated:end homePanel

// generated:begin homeBrand by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the brand line of the launcher: the soksak logo and the question where to start in the document doc and returns it. */
export function homeBrandElement(doc) {
  return homeBrandApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeBrand on root, an element that the caller holds, and returns root. */
export function homeBrandApply(root) {
  root.className = "home__brand";
  return root;
}
// generated:end homeBrand
// generated:begin homeLogo by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the soksak logo of the title bar, an image named by its label in the brand text color of the mode, home-brand-mark high in the document doc, drawing the declared image icon icon in the chrome color brand-text of the mode. */
export function homeLogoElement(doc, { icon, label } = {}) {
  const el = doc.createElement("span");
  el.className = "home__logo";
  el.setAttribute("role", "img");
  el.setAttribute("aria-label", label);
  el.innerHTML = iconMarkup(icon);
  return el;
}
// generated:end homeLogo
// generated:begin homeQuestion by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the question of the launcher, where to start, muted at set-text in the document doc, showing text. */
export function homeQuestionElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "home__question";
  el.textContent = text;
  return el;
}
// generated:end homeQuestion

/**
 * The search field of the launcher: a live text field that filters the rows by its command. The parts are the components homeSearchBox,
 * homeSearchIcon and homeSearchField of docs/spec/components/home.json and the key hint controlsSearchKey with its text of
 * docs/spec/components/controls.json; homeSearch only composes them (F1987-7.88).
 */
export function homeSearch() {
  const box = homeSearchBoxElement(document, { label: "프로젝트 찾기" });
  box.dataset.expose = "core.home.search-box";
  const input = homeSearchFieldElement(document, { name: "core.home.search", placeholder: "프로젝트 찾기 또는 폴더 경로 붙여넣기", label: "프로젝트 찾기" });
  input.dataset.command = "core.home.search";
  input.dataset.value = "query";
  input.dataset.live = "";
  box.append(homeSearchIconElement(document, { icon: homeIcon("search") }), input);
  // The hint is the key of core.home.search.focus in the key text of the platform, and no hint while that key is empty
  // (docs/spec/projects.md#project-home).
  const key = shortcutText("core.home.search.focus");
  if (key !== null) {
    const hint = controlsSearchKeyElement(document);
    hint.append(controlsSearchKeyTextElement(document, { text: key }));
    box.append(hint);
  }
  return box;
}

// generated:begin homeFoot by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the key hints of the home footer, each a key cap and its label, which start a new line when they do not fit in the document doc and returns it. */
export function homeFootElement(doc) {
  return homeFootApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeFoot on root, an element that the caller holds, and returns root. */
export function homeFootApply(root) {
  root.className = "home__hint";
  return root;
}
// generated:end homeFoot

// generated:begin homeFootKey by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the span of a key hint of the home footer, its key cap and then its label in the document doc and returns it. */
export function homeFootKeyElement(doc) {
  return homeFootKeyApply(doc.createElement("span"));
}

/** Sets the class and the attributes of homeFootKey on root, an element that the caller holds, and returns root. */
export function homeFootKeyApply(root) {
  root.className = "home__hint-pair";
  return root;
}
// generated:end homeFootKey

// generated:begin homeFootCap by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the key cap of a key hint of the home footer, in the mono font in a box of the edge line in the document doc, showing text. */
export function homeFootCapElement(doc, { text } = {}) {
  const el = doc.createElement("kbd");
  el.className = "home__hint-key";
  el.textContent = text;
  return el;
}
// generated:end homeFootCap

// generated:begin homeFootLabel by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the label of a key hint of the home footer, on one line in the document doc, showing text. */
export function homeFootLabelElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "home__hint-label";
  el.textContent = text;
  return el;
}
// generated:end homeFootLabel

// generated:begin homeActions by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the row of the launcher buttons, which starts a new line when they do not fit in the document doc and returns it. */
export function homeActionsElement(doc) {
  return homeActionsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeActions on root, an element that the caller holds, and returns root. */
export function homeActionsApply(root) {
  root.className = "home__actions";
  return root;
}
// generated:end homeActions
// generated:begin homeActionButton by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates a button of the launcher actions: the button of the component set, home-acts-h high, with its icon before its label, primary when it is the first action in the document doc, showing label, exposed as the element name. */
export function homeActionButtonElement(doc, { name, label, icon, primary = false } = {}) {
  const el = doc.createElement("button");
  el.className = "home-action";
  el.type = "button";
  el.classList.toggle("home-action--primary", primary);
  el.dataset.expose = name;
  el.insertAdjacentHTML("beforeend", designIcon(icon, "home"));
  const labelEl = doc.createElement("span");
  labelEl.className = "home-action__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end homeActionButton

// generated:begin homeList by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the project list of the home, a list box whose options are the project rows, with the group titles and the lines that stand in for the rows, the list box of the element name and the label in the document doc and returns it. */
export function homeListElement(doc, { name, label } = {}) {
  return homeListApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of homeList on root, an element that the caller holds, and returns root. */
export function homeListApply(root, { name, label } = {}) {
  root.className = "home__list";
  root.dataset.expose = name;
  root.setAttribute("role", "listbox");
  root.setAttribute("aria-label", label);
  return root;
}
// generated:end homeList

// generated:begin homeGroupTitle by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the title of a group of rows in the project list, Pinned or Recent in the document doc, showing text. */
export function homeGroupTitleElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-group__title";
  el.textContent = text;
  return el;
}
// generated:end homeGroupTitle

// generated:begin homeEntry by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the row that stands in for the rows of a typed path or git address that matches no project: a hint, the path or the address and the button that opens or clones it in the document doc and returns it. */
export function homeEntryElement(doc) {
  return homeEntryApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeEntry on root, an element that the caller holds, and returns root. */
export function homeEntryApply(root) {
  root.className = "home-entry";
  return root;
}
// generated:end homeEntry

// generated:begin homeEntryHint by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the hint of the row of a typed path, on one line in the document doc, showing text. */
export function homeEntryHintElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-entry__hint";
  el.textContent = text;
  return el;
}
// generated:end homeEntryHint

// generated:begin homeEntryValue by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the typed path or git address of the row that stands in for the rows, in the mono font, which wraps anywhere so the whole value stays readable in the document doc, showing text. */
export function homeEntryValueElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-entry__value";
  el.textContent = text;
  return el;
}
// generated:end homeEntryValue

// generated:begin homeNoResults by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the line that stands in for the rows of a query that matches no project, which wraps in the document doc, showing text, exposed when name is a string. */
export function homeNoResultsElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-no-results";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end homeNoResults

// generated:begin homeCloneProgress by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the last output line of git while a clone of the home runs, in the mono font on one line that its row cuts with an ellipsis in the document doc, showing text, exposed when name is a string. */
export function homeCloneProgressElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-clone-progress";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end homeCloneProgress

// generated:begin homeRow by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of one project row of the launcher: the mark, the name and path column, the meta and the row buttons, on bg4 under the pointer, on acc-soft while selected, with the rule line on its top edge while it follows another row, a group named label, in the document doc and returns it. */
export function homeRowElement(doc, { label = "", selected = false, separated = false } = {}) {
  return homeRowApply(doc.createElement("div"), { label, selected, separated });
}

/** Sets the class and the attributes of homeRow on root, an element that the caller holds, and returns root. */
export function homeRowApply(root, { label = "", selected = false, separated = false } = {}) {
  root.className = "home-row";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  root.classList.toggle("home-row--selected", selected);
  root.classList.toggle("home-row--separated", separated);
  return root;
}
// generated:end homeRow

// generated:begin homeRowMain by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the column of a project row that holds its name, its path and the notes of a folder or a layout that fails in the document doc and returns it. */
export function homeRowMainElement(doc) {
  return homeRowMainApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeRowMain on root, an element that the caller holds, and returns root. */
export function homeRowMainApply(root) {
  root.className = "home-row__main";
  return root;
}
// generated:end homeRowMain

// generated:begin homeRowName by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the name button of a project row, which opens the project, in the home name text, bold, with the Open badge of an open project after it in the document doc, showing label, exposed as the element name. */
export function homeRowNameElement(doc, { name, label, item = "", badge = [] } = {}) {
  const el = doc.createElement("button");
  el.className = "home-row__name";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  const labelEl = doc.createElement("span");
  labelEl.className = "home-row__name__label";
  labelEl.textContent = label;
  const badgeEl = doc.createElement("span");
  badgeEl.className = "home-row__name__badge";
  badgeEl.append(...badge);
  el.append(labelEl, badgeEl);
  return el;
}
// generated:end homeRowName

// generated:begin homeRowConfirm by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of a project row in its removal question: the question and the answer buttons on the faded error fill, with the rule line on its top edge while it follows another row in the document doc and returns it. */
export function homeRowConfirmElement(doc, { separated = false } = {}) {
  return homeRowConfirmApply(doc.createElement("div"), { separated });
}

/** Sets the class and the attributes of homeRowConfirm on root, an element that the caller holds, and returns root. */
export function homeRowConfirmApply(root, { separated = false } = {}) {
  root.className = "home-row-confirm";
  root.classList.toggle("home-row-confirm--separated", separated);
  return root;
}
// generated:end homeRowConfirm

// generated:begin homeRowQuestion by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the removal question of a project row: its name and that the folder stays, in fg on one line cut with an ellipsis in the document doc, showing text. */
export function homeRowQuestionElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "home-row-confirm__question";
  el.textContent = text;
  return el;
}
// generated:end homeRowQuestion

// generated:begin homeRowConfirmButtons by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the answer buttons of the removal question of a project row, Cancel and Remove in the document doc and returns it. */
export function homeRowConfirmButtonsElement(doc) {
  return homeRowConfirmButtonsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeRowConfirmButtons on root, an element that the caller holds, and returns root. */
export function homeRowConfirmButtonsApply(root) {
  root.className = "home-row-confirm__buttons";
  return root;
}
// generated:end homeRowConfirmButtons

// generated:begin homeRowPath by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the path of a project row in the mono font on one line that its row cuts with an ellipsis, whose whole text is its tooltip in the document doc, showing text, exposed as the element name. */
export function homeRowPathElement(doc, { name, text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-row__path";
  el.dataset.expose = name;
  el.title = text;
  el.textContent = text;
  return el;
}
// generated:end homeRowPath

// generated:begin homeRowMissing by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the note under the path of a project row whose folder cannot be read or whose stored layout fails, which wraps in the document doc, showing text, exposed when name is a string. */
export function homeRowMissingElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-row__missing";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end homeRowMissing

// generated:begin homeRowMeta by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the meta of a project row, a column of its lines that stand at its end and neither grow nor shrink in the document doc and returns it. */
export function homeRowMetaElement(doc) {
  return homeRowMetaApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeRowMeta on root, an element that the caller holds, and returns root. */
export function homeRowMetaApply(root) {
  root.className = "home-row__meta";
  return root;
}
// generated:end homeRowMeta

// generated:begin homeRowMetaLine by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates a line of the meta of a project row, the space count or the day of the last opening, on one line in the document doc, showing text. */
export function homeRowMetaLineElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-row__meta-line";
  el.textContent = text;
  return el;
}
// generated:end homeRowMetaLine
// generated:begin homeRowActions by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the pin and remove buttons of a project row, kept in their place and shown while the row is selected, pinned or under the pointer in the document doc and returns it. */
export function homeRowActionsElement(doc, { selected = false, pinned = false } = {}) {
  return homeRowActionsApply(doc.createElement("div"), { selected, pinned });
}

/** Sets the class and the attributes of homeRowActions on root, an element that the caller holds, and returns root. */
export function homeRowActionsApply(root, { selected = false, pinned = false } = {}) {
  root.className = "home-row__actions";
  root.dataset.selected = String(selected);
  root.dataset.pinned = String(pinned);
  return root;
}
// generated:end homeRowActions
// generated:begin homeRowPin by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the pin button of a project row, pressed while the project is pinned in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function homeRowPinElement(doc, { name, label, icon, item = "", pressed = false } = {}) {
  const el = doc.createElement("button");
  el.className = "home-row__pin";
  el.type = "button";
  el.setAttribute("aria-pressed", String(pressed));
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "home");
  return el;
}
// generated:end homeRowPin
// generated:begin homeRowRemove by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the remove button of a project row, which asks before the project leaves the list in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function homeRowRemoveElement(doc, { name, label, icon, item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "home-row__remove";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "home");
  return el;
}
// generated:end homeRowRemove
// generated:begin setupStatus by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the agent setup group (Integration status): the list of setup part rows and its summary/actions line in the document doc and returns it. */
export function setupStatusElement(doc) {
  return setupStatusApply(doc.createElement("div"));
}

/** Sets the class and the attributes of setupStatus on root, an element that the caller holds, and returns root. */
export function setupStatusApply(root) {
  root.className = "set-setups";
  return root;
}
// generated:end setupStatus
// generated:begin setupSummary by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the summary line of the agent setup: count badge (All installed / n of m differ), Check again, Install all in the document doc and returns it. */
export function setupSummaryElement(doc) {
  return setupSummaryApply(doc.createElement("div"));
}

/** Sets the class and the attributes of setupSummary on root, an element that the caller holds, and returns root. */
export function setupSummaryApply(root) {
  root.className = "set-actions";
  return root;
}
// generated:end setupSummary

// generated:begin projectMark by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the mark of a project or a plugin: the first letter of its name in mark-fg on the hue of its id in the document doc, showing text. */
export function projectMarkElement(doc, { text, id } = {}) {
  const el = doc.createElement("span");
  el.className = "mark";
  el.textContent = text;
  let hue = 0;
  for (const ch of id) hue = (hue * 31 + ch.charCodeAt(0)) % 360;
  el.style.setProperty("--hue", String(hue));
  return el;
}
// generated:end projectMark

// generated:begin projectColumn by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the column of the project tabs at the left or the right side of the work area, with its line on the inner edge, a group labelled by label in the document doc and returns it. */
export function projectColumnElement(doc, { name, label = "", place = "left" } = {}) {
  if (!["left","right"].includes(place)) throw new Error(`projectColumn place ${place} is not one of left, right`);
  return projectColumnApply(doc.createElement("div"), { name, label, place });
}

/** Sets the class and the attributes of projectColumn on root, an element that the caller holds, and returns root. */
export function projectColumnApply(root, { name, label = "", place = "left" } = {}) {
  root.className = "project-column";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  root.dataset.place = place;
  return root;
}
// generated:end projectColumn

// generated:begin projectRow by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the row of the project tabs under the work area, with its line on the top edge, as high as its padding, a tab and the line, a group named label, in the document doc and returns it. */
export function projectRowElement(doc, { label = "" } = {}) {
  return projectRowApply(doc.createElement("div"), { label });
}

/** Sets the class and the attributes of projectRow on root, an element that the caller holds, and returns root. */
export function projectRowApply(root, { label = "" } = {}) {
  root.className = "project-row";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end projectRow

// generated:begin projectTab by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/**
 * Creates a project tab chip of the title bar or of the row under the work area: its activity icon, its title and its close control, in
 * front on the color of its project in the document doc: a button exposed as the element name, titled and showing text, on while on, in the
 * color tint where its look reads it. Its caller adds the icon of its activity and its close control (projectTabClose).
 */
export function projectTabElement(doc, { name, text, on = false, tint = "" }) {
  const el = doc.createElement("button");
  el.className = "bar-tab";
  el.type = "button";
  el.dataset.expose = name;
  el.dataset.on = String(on);
  el.title = text;
  const title = doc.createElement("span");
  title.className = "bar-tab__name";
  title.textContent = text;
  el.append(title);
  if (tint !== "") {
    el.style.setProperty("--bar-tab-tint", tint);
    el.style.setProperty("--bar-tab-tint-at-project-tab-mix", `color-mix(in srgb, ${tint} var(--project-tab-mix), transparent)`);
  } else {
    el.style.removeProperty("--bar-tab-tint");
    el.style.removeProperty("--bar-tab-tint-at-project-tab-mix");
  }
  return el;
}
// generated:end projectTab

// generated:begin projectTabClose by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the close control of a project tab in the document doc: a span of the role button with the mark ✕, exposed as the element name. */
export function projectTabCloseElement(doc, { name }) {
  const el = doc.createElement("span");
  el.className = "bar-tab__x";
  el.setAttribute("role", "button");
  el.textContent = "✕";
  el.dataset.expose = name;
  return el;
}
// generated:end projectTabClose

// generated:begin projectColumnTab by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/**
 * Creates a project tab of the column of the project tabs, as wide as the column with its title in the middle and its close control over
 * its top right corner, in front on the color of its project in the document doc: a button exposed as the element name, titled and showing
 * text, on while on, in the color tint where its look reads it. Its caller adds the icon of its activity and its close control
 * (projectColumnTabClose).
 */
export function projectColumnTabElement(doc, { name, text, on = false, tint = "" }) {
  const el = doc.createElement("button");
  el.className = "bar-tab";
  el.type = "button";
  el.dataset.expose = name;
  el.dataset.on = String(on);
  el.title = text;
  const title = doc.createElement("span");
  title.className = "bar-tab__name";
  title.textContent = text;
  el.append(title);
  if (tint !== "") {
    el.style.setProperty("--bar-tab-tint", tint);
    el.style.setProperty("--bar-tab-tint-at-project-tab-mix", `color-mix(in srgb, ${tint} var(--project-tab-mix), transparent)`);
  } else {
    el.style.removeProperty("--bar-tab-tint");
    el.style.removeProperty("--bar-tab-tint-at-project-tab-mix");
  }
  return el;
}
// generated:end projectColumnTab

// generated:begin projectColumnTabClose by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the close control of a project tab of the column, shown while the pointer or the keyboard focus is on its tab in the document doc: a span of the role button with the mark ✕, exposed as the element name. */
export function projectColumnTabCloseElement(doc, { name }) {
  const el = doc.createElement("span");
  el.className = "bar-tab__x";
  el.setAttribute("role", "button");
  el.textContent = "✕";
  el.dataset.expose = name;
  return el;
}
// generated:end projectColumnTabClose
// generated:begin setupControl by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the control of a setup row: the state badge of the part over its file, set-caption-gap apart in the document doc and returns it. */
export function setupControlElement(doc) {
  return setupControlApply(doc.createElement("div"));
}

/** Sets the class and the attributes of setupControl on root, an element that the caller holds, and returns root. */
export function setupControlApply(root) {
  root.className = "set-setup";
  return root;
}
// generated:end setupControl
// generated:begin setupFile by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the file of a setup part under its state, muted at the small text, which wraps anywhere in the document doc, showing text. */
export function setupFileElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-setup__file";
  el.textContent = text;
  return el;
}
// generated:end setupFile
