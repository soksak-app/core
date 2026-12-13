// Connects the UI elements of a document to declared commands.
//
// So that human operation and external requests (CLI, MCP) pass through the same command, a UI element points to the command to run
// with data-command and its handler runs the command. Fixed parameters are written as JSON in data-params. An element
// that enters a value adds that value as the parameter named by data-value
// (default value).
//
// The binder records the connected elements and the delegated roots, so audit finds the operable elements that are not connected to a command
// in the running document. The rules are "User interface" in docs/spec/exposure.md.

/** An operable element. For each such element, audit requires a command and an element name. */
export const INTERACTIVE = 'button, input, select, textarea, [role="button"], [contenteditable]:not([contenteditable="false"])';

// Actual connections across binders of one document. Weak keys do not retain detached elements or documents.
const documentConnections = new WeakMap();
const documentDelegations = new WeakMap();
const documentListeners = new WeakMap();
const notifyDocument = (document) => {
  for (const listener of documentListeners.get(document) ?? []) listener(); // default: a document with no binding observer has nobody to notify.
};

/** Observes connection changes in one document without changing an individual binder's audit scope. */
export function onDocumentBinding(document, listener) {
  if (!documentListeners.has(document)) documentListeners.set(document, new Set());
  const listeners = documentListeners.get(document);
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** All open roots of a document or subtree, discovered again for every audit. */
export function documentRoots(root) {
  const roots = [root];
  for (let i = 0; i < roots.length; i++) {
    for (const element of roots[i].querySelectorAll("*")) if (element.shadowRoot) roots.push(element.shadowRoot);
  }
  return roots;
}

// The implicit ARIA role of an input of each type (HTML-AAM). A type that HTML-AAM maps to no role has none here, and the row
// reports null for it.
const INPUT_ROLES = Object.freeze({
  button: "button", image: "button", reset: "button", submit: "button", checkbox: "checkbox", radio: "radio", range: "slider",
  number: "spinbutton", search: "searchbox", email: "textbox", tel: "textbox", text: "textbox", url: "textbox",
});
// The implicit ARIA role of a tag that needs no attribute to have it (HTML-AAM), for the roles of the native element tree.
const TAG_ROLES = Object.freeze({
  article: "article", dialog: "dialog", h1: "heading", h2: "heading", h3: "heading", h4: "heading", h5: "heading", h6: "heading", hr: "separator",
  img: "img", li: "listitem", meter: "meter", nav: "navigation", ol: "list", p: "paragraph", progress: "progressbar", search: "search", table: "table", td: "cell",
  th: "columnheader", tr: "row", ul: "list",
});
// The input types whose implicit role is combobox when the input names a list of suggestions (HTML-AAM).
const LIST_INPUTS = new Set(["email", "search", "tel", "text", "url"]);

/**
 * The ARIA role of an element: the first token of its role attribute, else the implicit role of its tag and input type, else
 * textbox for a contenteditable element, else null (docs/spec/exposure.md#user-interface). The audit and element.rect read it.
 * Implicit roles exist here for the elements of INTERACTIVE and the rows of TAG_ROLES; a library of the whole role computation is
 * not a dependency of the served page modules of this package.
 */
export function roleOf(element) {
  const explicit = element.getAttribute("role")?.trim().split(/\s+/)[0];
  // A group only groups: every host answers null for it (docs/spec/exposure.md).
  if (explicit) return explicit === "group" ? null : explicit;
  const tag = element.tagName.toLowerCase();
  if (Object.hasOwn(TAG_ROLES, tag)) return TAG_ROLES[tag];
  if (tag === "a") return element.hasAttribute("href") ? "link" : null;
  if (tag === "button") return "button";
  if (tag === "textarea") return "textbox";
  if (tag === "select") return element.multiple || element.size > 1 ? "listbox" : "combobox";
  if (tag === "input") {
    // default: an input without a known type attribute is a text input (HTML type attribute, missing and invalid value default).
    const type = element.type;
    if (element.hasAttribute("list") && LIST_INPUTS.has(type)) return "combobox";
    if (Object.hasOwn(INPUT_ROLES, type)) return INPUT_ROLES[type];
    // An input type that no ARIA role maps (hidden, file, color, date and the other pickers) has no role.
    return null;
  }
  if (element.matches('[contenteditable]:not([contenteditable="false"])')) return "textbox";
  return null;
}

// An element inside an inert subtree cannot be operated, so the audit does not examine it.
const operable = (element) => element.closest("[inert]") === null;

/** The label of an element in the audit: trimmed and cut to its first 40 characters, a character being a Unicode scalar value, so a character
 * outside the basic plane takes one of them (docs/spec/exposure.md#user-interface). */
export function labelText(text) {
  return Array.from(text.trim()).slice(0, 40).join("");
}

const auditRow = (element, connected) => ({
  role: roleOf(element),
  // default: an absent exposure or command is reported as null.
  expose: element.dataset.expose ?? null,
  command: connected ? element.dataset.command ?? null : null, // default: an absent command is reported as null in the audit row.
  // default: an element without an accessible name, title or text has empty text.
  text: labelText(element.getAttribute("aria-label") || element.title || element.textContent || ""),
});

/** Audits actual connections of all binders in the current document, including its open shadow roots. */
export function auditDocument(root) {
  const connected = (element) => {
    if (documentConnections.get(element)?.size) return true;
    if (!element.dataset.command) return false;
    for (let at = element; at; at = at.parentNode) if (documentDelegations.get(at)?.size) return true;
    return false;
  };
  return documentRoots(root).flatMap((part) => [...part.querySelectorAll(INTERACTIVE)])
    .filter((element) => operable(element) && (!connected(element) || !element.dataset.expose))
    .map((element) => auditRow(element, connected(element)));
}

/** The current value of a value input element. A checkbox yields a boolean. */
/**
 * The elements that carry a value: an input, a select, a textarea and the box of a Select of the component set (a button with
 * aria-haspopup listbox, formSelect), whose press opens its list and whose choice fires change.
 */
const VALUE_INPUTS = 'input, select, textarea, button[aria-haspopup="listbox"]';

export const valueOf = (el) => (el.type === "checkbox" ? el.checked : el.value);

/** The command and parameters that the element points to. When value exists, it is added as the value parameter. */
export function commandOf(el, value) {
  const name = el.dataset.command;
  if (!name) return null;
  const params = el.dataset.params ? JSON.parse(el.dataset.params) : {};
  // default: a control without data-value sends its value as the value parameter (docs/spec/exposure.md).
  if (value !== undefined) params[el.dataset.value ?? "value"] = value;
  return { name, params };
}

/**
 * Creates one binder.
 *
 *     run(name, params, el)  runs a command. el is the operated element. Returns a promise
 *     check(name)        throws when the name is not a declared command
 *     changed()          called when the connections change. The audit result may have changed
 */
export function createBinder(run, { check, changed = () => {} }) {
  if (typeof check !== "function") throw new Error("createBinder requires check");
  const bound = new WeakSet();
  const roots = new WeakSet();
  const cleanup = new Set();
  const tracked = new Map();
  const owner = {};
  const track = (element, table) => {
    if (!table.has(element)) table.set(element, new Set());
    table.get(element).add(owner);
    if (!tracked.has(table)) tracked.set(table, new Set());
    tracked.get(table).add(element);
    notifyDocument(element.ownerDocument);
  };

  /** Marks an element with a command. The caller passes an input that a delegated root or the caller handles. */
  function mark(el, name, params, valueName) {
    check(name);
    el.dataset.command = name;
    if (params && Object.keys(params).length) el.dataset.params = JSON.stringify(params);
    else delete el.dataset.params;
    if (valueName) el.dataset.value = valueName;
    return el;
  }

  /**
   * Connects an element to a command. Runs the command when event occurs.
   *
   * When params is a function, it is evaluated with the event at run time. Such an element has no data-params.
   * The command does not run when when(event) is false. When the run fails, failed(error) is
   * called; without failed, the rejection goes to unhandledrejection of the document.
   */
  function bind(el, name, params = {}, { event = "click", stop = false, when, failed } = {}) {
    mark(el, name, typeof params === "function" ? null : params);
    const listener = (e) => {
      if (when && !when(e)) return;
      if (stop) e.stopPropagation();
      const done = run(name, typeof params === "function" ? params(e) : params, el);
      return failed ? Promise.resolve(done).catch(failed) : done;
    };
    el.addEventListener(event, listener);
    cleanup.add(() => el.removeEventListener(event, listener));
    bound.add(el);
    track(el, documentConnections);
    changed();
    return el;
  }

  /**
   * Marks an element whose events another owner runs, as a drawn spec node runs its own: it names its command, counts as connected in the
   * audit, and the delegation of a root around it runs nothing for it.
   */
  function attach(el, name, params = {}) {
    mark(el, name, params);
    bound.add(el);
    track(el, documentConnections);
    changed();
    return el;
  }

  /**
   * Connects the data-command elements in root by delegation. A press runs on click and a value input runs on change and
   * input (input only for elements with data-live). Elements connected directly with bind do not run.
   */
  function delegate(root, { failed } = {}) {
    const go = (found, el) => {
      const done = run(found.name, found.params, el);
      return failed ? Promise.resolve(done).catch(failed) : done;
    };
    const click = (e) => {
      const el = e.target.closest("[data-command]");
      // A directly connected element runs only with its own event. Running it again by delegation would run the command twice.
      if (!el || !root.contains(el) || bound.has(el) || el.matches(VALUE_INPUTS)) return;
      return go(commandOf(el), el);
    };
    root.addEventListener("click", click);
    cleanup.add(() => root.removeEventListener("click", click));
    for (const type of ["change", "input"]) {
      const listener = (e) => {
        const el = e.target.closest("[data-command]");
        if (!el || !root.contains(el) || bound.has(el) || !el.matches(VALUE_INPUTS)) return;
        if (type === "input" && !("live" in el.dataset)) return;
        return go(commandOf(el, valueOf(el)), el);
      };
      root.addEventListener(type, listener);
      cleanup.add(() => root.removeEventListener(type, listener));
    }
    roots.add(root);
    track(root, documentDelegations);
    changed();
    return root;
  }

  /** Whether the element is connected to a command: connected directly, or pointing to a command inside a delegated root. */
  function connected(el) {
    if (bound.has(el)) return true;
    if (!el.dataset.command) return false;
    // parentElement stops at a ShadowRoot. A surface module is mounted inside a shadow tree,
    // so reaching the delegated root requires following parentNode.
    for (let at = el; at; at = at.parentNode) if (roots.has(at)) return true;
    return false;
  }

  /**
   * The operable elements in root that are not connected to a command or have no element name.
   * Each element is {role, expose, command, text}.
   */
  function audit(root) {
    return [...root.querySelectorAll(INTERACTIVE)]
      .filter((el) => operable(el) && (!connected(el) || !el.dataset.expose))
      .map((el) => auditRow(el, connected(el)));
  }

  /** Runs a declared command. It is used by user operations that are not element events, such as the result of a continuous gesture or a native action. */
  function runDeclared(name, params = {}) {
    check(name);
    return run(name, params);
  }

  return { mark, bind, attach, delegate, audit, run: runDeclared, dispose() {
    cleanup.forEach((dispose) => dispose());
    cleanup.clear();
    const documents = new Set();
    for (const [table, elements] of tracked) for (const element of elements) {
      table.get(element)?.delete(owner);
      documents.add(element.ownerDocument);
    }
    tracked.clear();
    for (const document of documents) notifyDocument(document);
  } };
}
