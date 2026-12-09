// The shapes of the room components (the family room of docs/spec/components/room.json): the views of the clubhouse plugin draw them, and
// no workbench does. scripts/generate-components.mjs writes each component into a generated block of this file, and
// scripts/generate-view-ui.mjs copies the file into @soksak/plugin-api as ui-room.js, so a room view draws the shapes of the spec.
//
// This module imports nothing and draws in the document that it is given.

// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** Creates the state dot of a member row: work while the room waits for its answer, wait while its program asks, idle while its session is open, none without an open session in the document doc, in the tone of state. */
export function roomStateDotElement(doc, { state = null } = {}) {
  const el = doc.createElement("span");
  el.className = "room-dot";
  if (state !== null) el.dataset.state = state;
  return el;
}
// generated:end roomStateDot
// generated:begin roomBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** Sets the class of root to a line of a member in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the lines wide, at the start and returns root. */
export function roomBubbleElement(root) {
  root.className = "room-bubble";
  return root;
}
// generated:end roomBubble

// generated:begin roomOwnerBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** Sets the class of root to a line of the owner in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the lines wide, at the end and returns root. */
export function roomOwnerBubbleElement(root) {
  root.className = "room-owner-bubble";
  return root;
}
// generated:end roomOwnerBubble

// generated:begin roomMention by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
// owner is the flag of its holder, which the caller passes; nothing is inherited.
/** Creates an @name inside a bubble body, in the rail color, and in the text color of the owner bubble that holds it in the document doc, showing text. */
export function roomMentionElement(doc, { text, owner = false } = {}) {
  const el = doc.createElement("span");
  el.className = "room-mention";
  el.classList.toggle("room-mention--owner", owner);
  el.textContent = text;
  return el;
}
// generated:end roomMention

// generated:begin roomHead by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** Sets the class of root to the head band of the room view: the group name, the summary Badges, then resume and stop at the end; below the room head width it stacks them and returns root. */
export function roomHeadElement(root) {
  root.className = "room-head";
  return root;
}
// generated:end roomHead

// generated:begin roomUnseenPill by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** Sets the class of root to the row of the pill over the bottom of the lines that counts the lines unseen while the person reads above and returns root. */
export function roomUnseenPillElement(root) {
  root.className = "room-pill";
  return root;
}
// generated:end roomUnseenPill

// generated:begin roomComposer by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** Creates the multi-line input of the room composer, which lists the names to mention above itself while the person types @ in the document doc, showing value, exposed as the element name. */
export function roomComposerElement(doc, { name, value = "", hint, people = [], person, choose = () => {} } = {}) {
  const el = doc.createElement("textarea");
  el.className = "room-composer";
  el.rows = 1;
  el.addEventListener("input", () => {
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  });
  el.dataset.expose = name;
  el.placeholder = hint;
  el.value = value;
  // The choices of people show above the field while it holds the focus; Escape hides them until el.suggest gives new ones.
  let list = null;
  let at = 0;
  let hidden = null;
  const close = () => {
    list?.remove();
    list = null;
  };
  const highlight = (index) => {
    at = index;
    [...list.children].forEach((each, i) => each.classList.toggle("room-composer-opt--hi", i === index));
    list.children[index].scrollIntoView?.({ block: "nearest" });
  };
  const show = () => {
    close();
    if (people.length === 0 || hidden === people || !el.matches(":focus")) return;
    list = doc.createElement("div");
    list.className = "room-composer-sug";
    list.setAttribute("role", "listbox");
    for (const { value, text } of people) {
      const item = doc.createElement("div");
      item.className = "room-composer-opt";
      item.setAttribute("role", "option");
      item.dataset.expose = person;
      item.textContent = text;
      // The press keeps the focus in the field.
      item.addEventListener("mousedown", (event) => event.preventDefault());
      item.addEventListener("mousemove", () => highlight([...list.children].indexOf(item)));
      item.addEventListener("click", () => {
        hidden = people;
        close();
        choose(value, el);
      });
      list.append(item);
    }
    el.after(list);
    highlight(0);
    // Where the window has no room above the field and more below it, the list flips below the field.
    const box = list.getBoundingClientRect();
    const near = el.getBoundingClientRect();
    if (box.top < 0 && doc.defaultView.innerHeight - near.bottom > near.top) list.classList.add("room-composer-sug--below");
  };
  el.addEventListener("focus", show);
  el.addEventListener("blur", close);
  el.addEventListener("keydown", (event) => {
    if (list === null) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      event.stopImmediatePropagation();
      highlight((at + (event.key === "ArrowDown" ? 1 : -1) + people.length) % people.length);
    } else if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      event.stopImmediatePropagation();
      list.children[at].click();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopImmediatePropagation();
      hidden = people;
      close();
    }
  });
  /** Gives the field the choices next in place of people. */
  el.suggest = (next) => {
    people = next;
    show();
  };
  return el;
}
// generated:end roomComposer
