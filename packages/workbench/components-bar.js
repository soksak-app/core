// The components of the project and space tab strips of the top bar: a tab, its name and its close control, the rename field that
// takes the place of a tab, the + button of a strip, and the column of project tabs at a side of the work area (bar-tabs.js). Each
// object of these strips is drawn here once; the module bar-tabs.js sets the commands, the exposure and the state of each object.

/** Tints a selected project tab with its project color, the background of the tab (app.css .bar-tab[data-tinted=true]). */
export function tintBarTab(el, color) {
  el.dataset.tinted = "true";
  el.style.setProperty("--project-color", color);
}

/** A tab button of a strip. Its name and close control are appended by the module that owns its state. */
export function barTab() {
  const el = document.createElement("button");
  el.className = "bar-tab";
  el.type = "button";
  return el;
}

/** The name of a tab. */
export function barTabName(text) {
  const name = document.createElement("span");
  name.className = "bar-tab__name";
  name.textContent = text;
  return name;
}

/** The close control of a tab, which is a button-role element with the mark of a cross. */
export function barTabClose() {
  const x = document.createElement("span");
  x.className = "bar-tab__x";
  x.setAttribute("role", "button");
  x.textContent = "✕";
  return x;
}

/** The input that replaces a tab while it is renamed. */
export function barRenameField() {
  const input = document.createElement("input");
  input.className = "bar-tab__root";
  return input;
}

/** The + button at the end of a strip. */
export function barAddButton(text) {
  const b = document.createElement("button");
  b.className = "bar-tab bar-tab--add";
  b.type = "button";
  b.textContent = text;
  return b;
}

/** The column of project tabs at the left or the right side of the work area. */
export function projectColumn(place) {
  const column = document.createElement("div");
  column.className = `project-column project-column--${place}`;
  return column;
}
