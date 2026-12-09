// The settings tab chip beside the project tabs, and the container that the settings content is mounted into (docs/spec/settings.md#opening-and-closing).
// The settings module supplies the content and its state: mount(container) draws the content, front() tells whether the settings tab is in front,
// and open() tells whether the window has a settings tab. Each is injected so that the chip depends on no module that does not yet export it.
import { bind } from "./commands.js";
import { chromeSettingsChipCloseElement, chromeSettingsChipElement, chromeSettingsChipOpenElement, closedHintElement, chromeSettingsChipApply, closedHintApply } from "./components-shell.js";
import { closedHintContent } from "./settings-components.js";

/**
 * The value of body[data-screen]: the settings tab is a tab of the work screen, so while it is in front on the project home, the
 * body shows the work screen and the project home stays hidden (docs/spec/external-sidebars.md#window-tools).
 */
export function screenOfWindow({ browsing, settingsFront }) {
  return browsing && !settingsFront ? "home" : "workspace";
}

/**
 * Draws the chip into root and returns the state it draws. root holds the chip button and the close control; the content container is
 * the element that the settings module mounts into while the settings tab is in front.
 */
export function createSettingsChip(root, container, { mount, front, open, hint = null }) {
  if (typeof mount !== "function" || typeof front !== "function" || typeof open !== "function") {
    throw new Error("the settings chip needs the mount, front and open functions of the settings module");
  }
  // The chip is the group chromeSettingsChip of its open button, the gear and the label, and its close control, the design .tchip-x
  // with the icon settings-close (docs/spec/components/menu.json).
  const doc = root.ownerDocument;
  chromeSettingsChipApply(root);
  const openButton = chromeSettingsChipOpenElement(doc, { name: "core.settings-tab.chip", label: "설정", icon: "settings" });
  const closeButton = chromeSettingsChipCloseElement(doc, { name: "core.settings-tab.close", label: "설정 탭 닫기", icon: "settings-close" });
  root.replaceChildren(openButton, closeButton);
  bind(openButton, "core.settings.open", {});
  bind(closeButton, "core.settings.close", {});
  let mounted = false;
  // A window that has closed its settings tab shows the hint on the work screen until the tab opens again (docs/spec/settings.md#opening-and-closing).
  // Nothing is stored: the hint depends on whether this page has opened the tab, so a window that never opened it shows no hint.
  let opened = false;
  let closed = false;
  if (hint) {
    closedHintApply(hint);
    const hintContent = closedHintContent();
    hint.replaceChildren(...hintContent);
    bind(hintContent[1], "core.settings.open", {});
  }
  /** Draws the chip for the current state. The content is mounted once, the first time the settings tab is in front. work tells whether the work screen is in front, where the hint shows. */
  function draw(work = false) {
    const shown = open();
    root.hidden = !shown;
    const isFront = shown && front();
    // The group and its open button take the state active while the tab is in front (.tgroup.on and .tgroup.on .tchip of the design).
    chromeSettingsChipApply(root, { active: isFront });
    openButton.toggleAttribute("data-active", isFront);
    container.hidden = !isFront;
    // While the tab is in front, the work surfaces are not drawn; the window hides them through the work screen.
    if (isFront && !mounted) { mount(container); mounted = true; }
    if (shown) opened = true;
    closed = opened && !shown;
    if (hint) hint.hidden = !(closed && work);
    return { open: shown, front: isFront, closed };
  }
  return { draw, state: () => ({ open: !root.hidden, front: root.hasAttribute("data-active"), closed }) };
}
