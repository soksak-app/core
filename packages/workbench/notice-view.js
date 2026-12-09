// The drawn notices of the window (docs/spec/notifications.md): the toasts under the bell in the three forms, the notice center in the popover
// or the drawer form, and the bell. The store (notices.js) decides what shows; this module only draws the state it reports and turns each press
// into a declared command. Elements are bound through the shared binder, so every press runs a declared command (AGENTS.md).
import { bind, mark } from "./commands.js";
import { chromeBellCountElement } from "./components-shell.js";
import { bellFace, noticeButton, noticeCardActionElement, noticeCardCloseElement, noticeCardLineElement, noticeCardMarkElement, noticeCardSeparatorElement, noticeCardTextElement, noticeCardTitleElement, noticeCenter, noticeCenterEntry, noticeCenterGroups, noticeClearAllButtonElement, noticeClearButtonElement, noticeEmptyElement, noticeEmptyMarkElement, noticeEmptyTextElement, noticeEntryActionsElement, noticeEntryBodyElement, noticeEntryMarkElement, noticeEntryTextElement, noticeEntryTitleElement, noticeFootElement, noticeFiltersElement, noticeFilterGroupElement, noticeFootTextElement, noticeGroupElement, noticeGroupLabelElement, noticeGroupNameElement, noticeHeadButtonElement, noticeHeadElement, noticeHeadingElement, noticeMetaElement, noticeProgressBarElement, noticeQuietLabelElement, noticeRemoveElement, noticeSettingsButtonElement, noticeSideElement, noticeSourceElement, noticeSpacerElement, noticeTimeElement, noticeUnreadDotElement, toastActionElement, toastActionRowElement, toastBarElement, toastBodyElement, toastBoxElement, toastCloseElement, toastHeadElement, toastLineCloseElement, toastLineElement, toastMarkElement, toastMoreElement, toastStackElement, toastTextElement, toastTitleElement } from "./components-notice.js";
import { onTabReports, onToastChange } from "./tab-reports.js";
import { value as settingValue } from "./settings.js";

// The glyph of each kind; the color is never the only mark (docs/spec/notifications.md#notices).
const GLYPH = { success: "notice-success", info: "notice-info", warning: "notice-warning", error: "notice-error", progress: "notice-progress" };

// The icon of a notice kind. The kinds are a closed set (notices.js KINDS), so a kind without an icon is a fault that fails.
function glyphOf(kind) {
  const name = GLYPH[kind];
  if (name === undefined) throw new Error(`no icon for notice kind ${kind}`);
  return name;
}
/** The options of the mark of a toast of a kind: the icon of the kind in its tone, turning while the notice is in progress. */
function markOf(kind) {
  return { icon: glyphOf(kind), kind, turning: kind === "progress" };
}
const GROUP_LABEL = { progress: "진행 중", today: "오늘", yesterday: "어제" };
const FILTER_LABEL = { all: "전체", problems: "오류·경고", progress: "진행 중" };
const FILTERS = ["all", "problems", "progress"];
const TOAST_LIMIT = 3;

// A press on an element that a notice holds: the pointer and the keyboard focus pause the timers of that notice. The undo toast of the
// settings tab holds its deadline of the store the same way (settings-toast.js).
export function holdWhile(node, store, id) {
  let pointer = false;
  let focus = false;
  const apply = () => store.hold(id, [pointer, focus].some(Boolean));
  node.addEventListener("pointerenter", () => { if (!pointer) { pointer = true; apply(); } });
  node.addEventListener("pointerleave", () => { if (pointer) { pointer = false; apply(); } });
  node.addEventListener("focusin", () => { if (!focus) { focus = true; apply(); } });
  node.addEventListener("focusout", () => { if (focus) { focus = false; apply(); } });
  return () => { if (pointer || focus) { pointer = false; focus = false; store.hold(id, false); } };
}

/** The bell of the title bar: the element core.chrome.notices, which runs core.notices.toggle and shows the unread entries (docs/spec/notifications.md#bell). */
export function createBell(document, store) {
  const button = noticeButton(document, "act notice-bell", "알림 센터", "core.chrome.notices", "core.notices.toggle", {});
  bellFace(button);
  button.dataset.on = "false";
  // The count is the badge chromeBellCount of the spec, in the tone problem while an unread notice is a warning or an error; a new one
  // replaces the last at each refresh, hidden while every notice is read.
  let count = null;
  button.refresh = () => {
    const status = store.status();
    const { unread, problems } = status;
    const next = chromeBellCountElement(document, { tone: problems ? "problem" : null, text: String(unread) });
    next.hidden = unread === 0;
    if (count === null) button.append(next);
    else count.replaceWith(next);
    count = next;
    button.dataset.tone = status.problems ? "problem" : "accent";
    button.dataset.on = String(status.open);
    button.title = status.unread === 0 ? "알림 센터" : `알림 센터, 읽지 않음 ${status.unread}개`;
  };
  return button;
}

/**
 * The status line of a card notice: the dot of its kind, the tab name when the notice comes from a tab that is not the active tab of its
 * card (tabName, else null), the title, the text, the first action in brackets and the close control, separated by middots
 * (docs/spec/notifications.md#card-status-line). The line is the element core.card.notice.
 */
export function cardNoticeLine(document, store, notice, tabName = null, item = null) {
  // The line is noticeCardLine of the spec: the light tone of a warning or an error, the role alert for an error and status otherwise.
  const line = noticeCardLineElement(document.createElement("div"), { kind: notice.kind });
  line.dataset.notice = notice.id;
  line.dataset.expose = "core.card.notice";
  // A sidebar keys its line by the sidebar, as a card keys it by the card (docs/spec/notifications.md#sidebar-notice).
  if (item !== null) line.dataset.item = item;
  // The mark is noticeCardMark of the spec, the icon of the kind in its tone, turning while the notice is in progress.
  line.append(noticeCardMarkElement(document, markOf(notice.kind)));
  // The tab name and the title are noticeCardTitle, the text noticeCardText and the middot between two parts noticeCardSeparator.
  const parts = [noticeCardTitleElement(document, { text: tabName === null ? notice.base : `${tabName} · ${notice.base}` })];
  if (notice.text !== "") parts.push(noticeCardTextElement(document, { text: notice.text }));
  const [action] = notice.actions;
  if (action) {
    // The first action is noticeCardAction, which the binder binds to the command of the action.
    const button = noticeCardActionElement(document, { name: "core.notices.action", text: `[${action.label}]` });
    // default: an action without parameters runs its command with none.
    bind(button, action.command, action.params ?? {});
    parts.push(button);
  }
  // The close control is noticeCardClose, which the binder binds to core.notices.close of the notice.
  const close = noticeCardCloseElement(document, { name: "core.notices.close", text: "닫기" });
  bind(close, "core.notices.close", { id: notice.id });
  parts.push(close);
  parts.forEach((part, index) => {
    if (index > 0) line.append(noticeCardSeparatorElement(document, { text: "·" }));
    line.append(part);
  });
  return line;
}

/** Draws the toasts, the center and the bell of the document. The page redraws them on each change of the notices. */
export function mountNoticeView(document, store) {
  // The holder is toastStack of the spec, which the form of the setting toastStyle places (docs/spec/notifications.md#toasts).
  const holder = toastStackElement(document.createElement("div"));
  holder.id = "toasts";
  const toastNodes = new Map();
  // The counter of the toasts that do not show, made at the first draw, when the core commands are declared: a press opens the notice
  // center (docs/spec/notifications.md#toasts).
  let counter = null;
  let container = document.body;
  let center = null;

  // A toast element keeps its identity across redraws, so the pointer and the focus on it are not lost.
  function toastNode(notice) {
    if (toastNodes.has(notice.id)) return toastNodes.get(notice.id);
    // The box is toastBoxElement or toastLineElement of the spec by the form, which fill sets; the body is toastBody of the spec.
    const node = toastBoxElement(document.createElement("div"));
    node.dataset.notice = notice.id;
    const body = toastBodyElement(document.createElement("div"));
    // The head is toastHead of the spec, the row of the mark and the title.
    const head = toastHeadElement(document.createElement("div"));
    // The mark, the title and the text are toastMark, toastTitle and toastText of the spec; fill draws their content (docs/spec/components/toast.json).
    head.append(toastMarkElement(document, markOf(notice.kind)), toastTitleElement(document, { text: "" }));
    const message = toastTextElement(document, { text: "" });
    // The actions are toastActionRow of the spec, which the body holds while the toast shows an action.
    const actions = toastActionRowElement(document.createElement("div"));
    // The close control is toastClose of the spec in the card and the deck forms and toastLineClose, the close control in the inverted
    // foregrounds of the line, in the line form; the binder binds each to core.notices.close of its notice.
    const closeOf = (control) => {
      bind(control, "core.notices.close", { id: notice.id });
      // The key of the close control is the notice id, which a modal answer names (obsoleteClose in host.js checks it).
      control.dataset.key = notice.id;
      return control;
    };
    const close = closeOf(toastCloseElement(document, { name: "core.notices.close", text: "닫기" }));
    const lineClose = closeOf(toastLineCloseElement(document, { name: "core.notices.close", text: "닫기" }));
    // The bar is toastBar of the spec, which fill draws each time the timer of the toast starts.
    const bar = toastBarElement(document, { left: null, time: 0 });
    node.parts = { body, head, message, actions, close, lineClose };
    node.append(body, close, bar);
    node.release = holdWhile(node, store, notice.id);
    node.setAttribute("role", notice.kind === "error" ? "alert" : "status");
    toastNodes.set(notice.id, node);
    return node;
  }

  // The remaining time that each toast node last ran its bar for; kept outside the DOM so that it is not drawn.
  const barRemaining = new WeakMap();

  // Draws the content of a toast from the notice record, with the first action only in the line form. The card and the deck forms draw
  // the box of the body, the close control and the bar; the line form draws the line of the head, the first action, the close control and
  // the bar, and no text (docs/spec/notifications.md#toasts).
  function fill(node, notice, toast, style, counted = []) {
    node.dataset.kind = notice.kind;
    const { body, head, message, actions, close, lineClose } = node.parts;
    // A notice keeps its id when its kind changes, as a progress notice ends in a success, so a mark of another kind is drawn anew.
    const drawn = head.querySelector(".toast__mark");
    if (drawn.dataset.kind !== notice.kind) drawn.replaceWith(toastMarkElement(document, markOf(notice.kind)));
    head.querySelector(".toast__title").textContent = toast.title;
    message.textContent = notice.text;
    actions.replaceChildren();
    const actionsOfToast = store.toastActions(notice.id);
    const shown = style === "line" ? actionsOfToast.slice(0, 1) : actionsOfToast;
    for (const action of shown) {
      // default: an action without parameters runs its command with none.
      // The action is toastAction of the spec, which the binder binds to the command of the action.
      const button = toastActionElement(document, { name: "core.notices.action", text: action.label });
      bind(button, action.command, action.params ?? {});
      button.dataset.id = notice.id;
      // Running an action closes its toast (docs/spec/notifications.md#toasts).
      button.addEventListener("click", () => store.close(notice.id));
      actions.append(button);
    }
    const bar = node.querySelector(".toast__bar");
    if (style === "line") {
      toastLineElement(node);
      // The count of the other toasts is a part of the line before its close control (docs/spec/notifications.md#toasts).
      node.replaceChildren(head, ...actions.children, ...counted, lineClose, bar);
    } else {
      toastBoxElement(node);
      body.replaceChildren(head, ...(notice.text === "" ? [] : [message]), ...(shown.length === 0 ? [] : [actions]));
      node.replaceChildren(body, close, bar);
    }
    // The bar is toastBar of the spec: it runs from full for the remaining time at its first draw and again when a restart raises the
    // remaining time, and a toast without a remaining time shows none. A redraw with a lower remaining time writes nothing, so the drawn HTML
    // carries no timer-driven width (docs/spec/notifications.md#toasts).
    // default: a toast bar without a recorded remaining time has none.
    const drawnFor = barRemaining.get(node) ?? null;
    const started = toast.remaining !== null && (drawnFor === null || toast.remaining > drawnFor);
    if (started || (toast.remaining === null && drawnFor !== null)) {
      const left = toast.remaining === null ? null : 1;
      node.querySelector(".toast__bar").replaceWith(toastBarElement(document, { left, time: toast.remaining ?? 0 }));
    }
    barRemaining.set(node, toast.remaining);
  }

  function drawToasts() {
    const style = settingValue("toastStyle");
    const toasts = store.toasts();
    const live = new Set(toasts.map((t) => t.id));
    for (const [id, node] of toastNodes) {
      if (live.has(id)) continue;
      node.release();
      node.remove();
      toastNodes.delete(id);
    }
    toastStackElement(holder, { form: style });
    // card shows three toasts and counts the rest; line shows one; deck shows the stack, which the rules spread on hover.
    const shownCount = style === "card" ? Math.min(toasts.length, TOAST_LIMIT) : style === "line" ? Math.min(toasts.length, 1) : toasts.length;
    const rest = toasts.length - shownCount;
    // default: the toast counter is created when the first toast needs it.
    // The count is toastMore of the spec, whose tone error draws the line form (docs/spec/notifications.md#toasts).
    counter ??= toastMoreElement(document, { name: "core.toasts.more", text: "" });
    bind(counter, "core.toasts.list", { open: !store.toastStatus().listOpen });
    counter.hidden = rest === 0;
    counter.textContent = style === "line" ? String(rest) : `+${rest}개 더`;
    // The line form shows the count of the other notices in the error tone (docs/spec/notifications.md#toasts).
    if (style === "line") counter.dataset.tone = "error";
    else delete counter.dataset.tone;
    const nodes = toasts.map((toast, index) => {
      const notice = store.notice(toast.id);
      const node = toastNode(notice);
      // The listed toasts of the line form are drawn in the card form (docs/spec/notifications.md#toasts).
      const form = style === "line" && index > 0 ? "card" : style;
      fill(node, notice, toast, form, style === "line" && index === 0 && rest > 0 ? [counter] : []);
      return node;
    });
    const shown = nodes.slice(0, shownCount);
    // The line form shows the other toasts in the card form above the line while the list is open: items of the same stack, the newest
    // lowest (docs/spec/notifications.md#toasts).
    const listed = style === "line" && store.toastStatus().listOpen ? nodes.slice(1) : [];
    for (const node of nodes) if (!shown.includes(node) && !listed.includes(node)) node.release();
    // The stack is a reversed column: its first item is the lowest, and the count of the card form is the item above its toasts.
    holder.replaceChildren(...shown, ...listed, ...(style === "line" ? [] : [counter]));
    holder.hidden = nodes.length === 0;
    if (holder.parentElement !== container) container.append(holder);
    if (holder.parentElement !== container) container.append(holder);
  }

  function drawCenter() {
    const status = store.status();
    // The entries with their group: status() reports the entries of core.notices without the group, which the groups need.
    const entries = store.entries();
    if (!status.open) {
      center?.remove();
      center = null;
      return;
    }
    if (!center) center = noticeCenter(document);
    center.dataset.style = status.style;
    center.dataset.expose = "core.notices.panel";
    center.setAttribute("aria-label", "알림");
    // The head is noticeHead of the spec; the space after the title moves the buttons to its end.
    const head = noticeHeadElement(document.createElement("header"));
    head.append(noticeHeadingElement(document, { text: "알림" }), noticeSpacerElement(document));
    // The read-all and close buttons are noticeHeadButton of the spec and the gear is noticeSettingsButton, which the binder binds to their
    // commands. read-all is disabled while no notice is unread, as the design states (disabled:!unread).
    const readAll = noticeHeadButtonElement(document, { name: "core.notices.read-all", text: "모두 읽음으로", icon: "notice-read", disabled: status.unread === 0 });
    bind(readAll, "core.notices.read-all", {});
    const gear = noticeSettingsButtonElement(document, { name: "core.notices.settings", text: "알림 설정" });
    bind(gear, "core.settings-tab.nav", { page: "behavior", group: "notices" });
    const close = noticeHeadButtonElement(document, { name: "core.notices.toggle", text: "알림 센터 닫기", icon: "close" });
    bind(close, "core.notices.toggle", {});
    head.append(readAll, gear, close);
    // The row is noticeFilters of the spec; the filters are noticeFilterGroup, a radio group whose arrows, Home and End move and choose, and
    // each radio runs core.notices.filter with its filter. The store holds only the three filters, so another value is a fault.
    const filters = noticeFiltersElement(document.createElement("div"));
    const options = FILTERS.map((filter) => {
      const count = entries.filter((e) => (filter === "all" ? true : filter === "problems" ? e.kind === "warning" || e.kind === "error" : e.kind === "progress")).length;
      return { value: filter, text: `${FILTER_LABEL[filter]} ${count}` };
    });
    const { box: group, segments } = noticeFilterGroupElement(document, { name: "core.notices.filters", choice: "core.notices.filter", label: "거르기", options, now: status.filter,
      report: (text) => { throw new Error(text); } });
    for (const { value, el } of segments) bind(el, "core.notices.filter", { filter: value });
    filters.append(group, noticeSpacerElement(document));
    const quiet = settingValue("quietToasts") === true;
    // The switch Quiet runs core.settings.set with the patch of quietToasts (docs/spec/notifications.md#notice-center).
    // The switch is the shared Toggle of the component set (.set-toggle) after its label, which names it.
    const quietButton = noticeButton(document, "notice-center__quiet set-toggle", undefined, "core.notices.quiet", "core.settings.set", { patch: { quietToasts: !quiet }, scope: "common" });
    quietButton.setAttribute("role", "switch");
    quietButton.setAttribute("aria-checked", String(quiet));
    quietButton.setAttribute("aria-label", "조용히");
    filters.append(noticeQuietLabelElement(document, { text: "조용히" }), quietButton);
    const groups = noticeCenterGroups(document);
    const shownEntries = entries.filter((e) => status.filter === "all" || (status.filter === "problems" ? e.kind === "warning" || e.kind === "error" : e.kind === "progress"));
    const order = ["progress", ...new Set(shownEntries.map((e) => e.group).filter((g) => g !== "progress"))];
    for (const group of order) {
      const entries = shownEntries.filter((e) => e.group === group);
      if (entries.length === 0) continue;
      // The group is noticeGroup of the spec, a column of its label and its entries.
      const section = noticeGroupElement(document.createElement("section"));
      const label = noticeGroupLabelElement(document.createElement("div"));
      // default: an earlier day has no label, so its group id, the day, is its label.
      label.append(noticeGroupNameElement(document, { text: GROUP_LABEL[group] ?? group }));
      // The button 지우기 is noticeClearButton of the spec, which the binder binds to core.notices.clear of its group.
      if (group !== "progress") {
        const clear = noticeClearButtonElement(document, { name: "core.notices.clear", text: "지우기" });
        bind(clear, "core.notices.clear", { group });
        label.append(clear);
      }
      section.append(label);
      for (const entry of entries) section.append(entryNode(entry));
      groups.append(section);
    }
    const foot = noticeFootElement(document.createElement("footer"));
    foot.append(noticeFootTextElement(document, { text: "오류는 지울 때까지, 나머지는 7일 동안 남는다" }));
    // The button 모두 지우기 is noticeClearAllButton of the spec, which the binder binds to core.notices.clear-all.
    const clearAll = noticeClearAllButtonElement(document, { name: "core.notices.clear-all", text: "모두 지우기" });
    bind(clearAll, "core.notices.clear-all", {});
    foot.append(clearAll);
    if (groups.childElementCount === 0) {
      // The empty state of the list: the bell and the text of the filter.
      const empty = noticeEmptyElement(document.createElement("div"));
      empty.append(noticeEmptyMarkElement(document, { icon: "bell" }), noticeEmptyTextElement(document, { text: status.filter === "all" ? "알림이 없다" : "해당하는 알림이 없다" }));
      groups.append(empty);
    }
    center.replaceChildren(head, filters, groups, foot);
    if (center.parentElement !== container) container.append(center);
  }

  function entryNode(entry) {
    const node = noticeCenterEntry(document);
    node.dataset.kind = entry.kind;
    node.dataset.id = entry.id;
    node.dataset.read = String(entry.read);
    // The mark is noticeEntryMark of the spec in the tone of the kind, turning while the entry is in progress.
    const mark = noticeEntryMarkElement(document, { icon: glyphOf(entry.kind), kind: entry.kind, turning: entry.kind === "progress" });
    // The ring of a progress entry is the element that the check of the turning ring samples (docs/spec/notifications.md#notice-center).
    if (entry.kind === "progress") mark.dataset.expose = "core.notices.ring";
    // The body is noticeEntryBody of the spec, a column in the free width of the entry.
    const body = noticeEntryBodyElement(document.createElement("div"));
    body.append(noticeEntryTitleElement(document, { text: entry.title }));
    if (entry.text) body.append(noticeEntryTextElement(document, { text: entry.text }));
    if (entry.kind === "progress") body.append(noticeProgressBarElement(document, entry.progress));
    const meta = noticeMetaElement(document.createElement("div"));
    meta.append(noticeSourceElement(document, { text: sourceChip(entry.source) }));
    body.append(meta);
    const actions = noticeEntryActionsElement(document.createElement("div"));
    // default: an action without parameters runs its command with none.
    // The action is toastAction of the spec, which the binder binds to the command of the action.
    for (const action of entry.actions) {
      const button = toastActionElement(document, { name: "core.notices.action", text: action.label });
      bind(button, action.command, action.params ?? {});
      actions.append(button);
    }
    // An entry without actions has no row of actions.
    if (actions.childElementCount > 0) body.append(actions);
    // The side column holds the time and, while the notice shows as a toast or on a status line, the close control of the entry,
    // because core.notices.close closes only a shown notice; a progress entry has none (docs/spec/notifications.md#notice-center).
    const side = noticeSideElement(document.createElement("div"));
    side.append(noticeTimeElement(document, { text: new Date(entry.at).toTimeString().slice(0, 5) }));
    if (entry.kind !== "progress" && store.shown(entry.id)) {
      // The close control is noticeRemove of the spec, which the binder binds to core.notices.close of the entry.
      const remove = noticeRemoveElement(document, { name: "core.notices.close", text: `${entry.title} 지우기` });
      bind(remove, "core.notices.close", { id: entry.id });
      side.append(remove);
    }
    node.append(mark, body, side);
    // An unread entry shows the unread dot in the tone of its kind.
    if (!entry.read) node.append(noticeUnreadDotElement(document, { kind: entry.kind }));
    // A press on the entry reads it (core.notices.read); the press on a card entry also focuses its card (docs/spec/notifications.md#notice-center).
    node.dataset.expose = "core.notices.entry";
    bind(node, "core.notices.read", { id: entry.id });
    if (entry.source.kind === "card") {
      node.addEventListener("click", (event) => {
        if (event.target.closest("button")) return;
        store.focusCard(entry.source.card);
      });
    }
    return node;
  }

  const sourceChip = (source) => {
    if (source.kind === "card") return source.label;
    if (source.kind === "plugin") return source.plugin;
    if (source.kind === "settings") return "설정";
    return "soksak";
  };

  function redrawCenter() {
    drawCenter();
    // core.notices.show scrolls the center to its entry and marks it as the shown entry.
    const shown = store.state.shown;
    const target = shown === null ? null : center?.querySelector(`.notice-center__entry[data-id="${shown}"]`);
    if (target) {
      target.dataset.shown = "true";
      target.scrollIntoView({ block: "nearest" });
    }
    for (const bell of document.querySelectorAll(".notice-bell")) bell.refresh();
  }

  function redraw() {
    drawToasts();
    redrawCenter();
  }

  // The toasts lie in front of the foreground content of a dialog or the window, and keep the same stack (errors.place).
  // The toast bar redraws only when the shown toasts change; the center and the bell redraw on every change of an entry.
  onToastChange(drawToasts);
  onTabReports(redrawCenter);
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    if (store.toastStatus().listOpen) store.setList(false);
    else if (store.status().open) store.toggle();
  });

  return {
    redraw,
    place(root) {
      if (root === container) return;
      container = root;
      if (holder.childElementCount > 0) container.append(holder);
      if (center) container.append(center);
    },
    // A key that is not a notice id answers another control, so it is not an obsolete close (host.js passes it on).
    obsoleteClose(key, root) {
      if (!/^notice-\d+$/.test(key)) return false;
      return !store.toasts().some((t) => t.id === key) || !(root?.querySelector(`[data-notice="${key}"]`));
    },
  };
}

