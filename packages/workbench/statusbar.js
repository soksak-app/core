// The status bar at the bottom of the main window (docs/spec/external-sidebars.md#status-bar): the project name, the card count, the theme
// and the mode of the window, and the key hint of the settings. Each text is read from its status when the bar is drawn.
import {
  statusBarElement, statusButtonElement, statusKeyElement, statusSpacerElement, statusTextElement, statusSeparatorElement,
} from "./components-bars.js";
import { shortcutText } from "./settings-components.js";

/**
 * Creates the bar in root. project() gives the project of the window or null, cards() the number of cards of the grid, and theme() and
 * mode() the applied values of the settings. draw(visible) shows the bar and writes its texts, or hides it when visible is false.
 */
export function createStatusBar(root, { project, cards, theme, mode }) {
  const doc = root.ownerDocument;
  statusBarElement(root);
  const projectItem = statusTextElement(doc, { text: "", name: "core.statusbar.project" });
  const cardsItem = statusTextElement(doc, { text: "", name: "core.statusbar.cards" });
  const themeItem = statusTextElement(doc, { text: "", name: "core.statusbar.theme" });
  root.append(statusButtonElement(doc, { label: "홈", name: "core.statusbar.home" }), projectItem, cardsItem, themeItem, statusSpacerElement(doc));
  // The key hint is the key of core.settings.open in the key text of the platform, and no hint while that key is empty.
  const settingsKey = shortcutText("core.settings.open");
  if (settingsKey !== null) root.append(statusKeyElement(doc, `${settingsKey} 설정`));
  return {
    draw(visible) {
      root.hidden = !visible;
      if (!visible) return;
      const current = project();
      projectItem.hidden = current === null;
      projectItem.textContent = current === null ? "" : current.title;
      cardsItem.textContent = `카드 ${cards()}`;
      themeItem.textContent = `${theme()} · ${mode()}`;
    },
  };
}

/**
 * Creates the status line of the project home (docs/spec/external-sidebars.md#status-bar): the number of projects, the number of open
 * projects, the enabled and installed plugins, the button back to the work screen and the button for a new window. count() and open() give
 * the two numbers of projects, plugins() gives the enabled and the installed plugin counts, and canReturn() tells whether the window has a
 * work screen to return to. draw(visible) shows the line and writes its texts, or hides it when visible is false.
 */
export function createHomeStatusBar(root, { count, open, plugins, canReturn }) {
  const doc = root.ownerDocument;
  statusBarElement(root);
  const projectsItem = statusTextElement(doc, { text: "", name: "core.home.status.projects" });
  const openItem = statusTextElement(doc, { text: "", name: "core.home.status.open" });
  const pluginsItem = statusTextElement(doc, { text: "", name: "core.home.status.plugins" });
  const backItem = statusButtonElement(doc, { label: "← 작업 화면으로", name: "core.home.status.back" });
  root.append(projectsItem, statusSeparatorElement(doc, "·"), openItem, pluginsItem, backItem, statusSpacerElement(doc),
    statusButtonElement(doc, { label: "+ 새 창", name: "core.home.status.new" }));
  return {
    draw(visible) {
      root.hidden = !visible;
      if (!visible) return;
      projectsItem.textContent = `프로젝트 ${count()}`;
      openItem.textContent = `열림 ${open()}`;
      const { enabled, installed } = plugins();
      pluginsItem.textContent = `플러그인 ${enabled}/${installed}`;
      backItem.hidden = !canReturn();
    },
  };
}
