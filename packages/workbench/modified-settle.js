// The questions about modified surfaces before an operation of the window that ends them (docs/spec/plugins.md#tab-reports): closing the
// window, quitting, removing a space or a project, applying a plugin change and closing a card. The window asks about the tabs of the shown
// space, then about the section surfaces of the shown space by sidebar, then about the tabs of the other spaces in their order. The mygo
// and gpuikit workbenches order the same questions (docs/spec/cases/modified-settle.json).

const SIDES = ["left", "right", "top", "bottom"];

/** The error that the save command save shows when it answers and leaves its surface of kind tab or section modified. */
export const unsavedText = (save, kind) => `저장하지 못했습니다 · ${save} left the ${kind} modified`;

/** The command of plugin in saves, or null when the plugin declares no surface.save. */
const saveOf = (saves, plugin) => (Object.hasOwn(saves, plugin) ? saves[plugin] : null);

// sidebarOrder returns the place of the sidebar id among the sidebars of a space whose cards are cards: the window sidebars left, right,
// top and bottom first, then the sidebars of the cards in the order of the cards and of their sides. A sidebar of no known place goes last.
function sidebarOrder(cards, id) {
  const window = SIDES.indexOf(id);
  if (window >= 0) return window;
  const split = id.lastIndexOf(":");
  const card = split < 0 ? -1 : cards.findIndex((each) => each.id === id.slice(0, split));
  const side = split < 0 ? -1 : SIDES.indexOf(id.slice(split + 1));
  if (card < 0 || side < 0) return Number.MAX_SAFE_INTEGER;
  return SIDES.length * (card + 1) + side;
}

// modifiedQuestions returns the questions about the modified surfaces of spaces in the order that the window asks them, up to and with the
// question about kept, and whether the operation proceeds. spaces are the spaces of the window in the order of its project tabs and of
// their spaces, each {id, shown, cards: [{id, tabs: [{id, plugin}]}], sidebars: [{id, sections: [{surface, plugin}]}]}; only the shown space
// holds section surfaces. saves maps each plugin that declares surface.save to its command; modified lists the modified surfaces; kept is
// the surface whose question is answered with 닫지 않기, or null. Each question says whether 저장하고 닫기 is offered (save) and the error
// of a save that leaves the surface modified (unsaved).
export function modifiedQuestions(spaces, saves, modified, kept) {
  const offer = (save, kind) => ({ save: save !== null, unsaved: save === null ? null : unsavedText(save, kind) });
  const changed = new Set(modified);
  const tabs = (space) =>
    space.cards.flatMap((card) =>
      card.tabs.filter((tab) => changed.has(tab.id)).map((tab) => ({ surface: tab.id, kind: "tab", space: space.id, card: card.id, ...offer(saveOf(saves, tab.plugin), "tab") })),
    );
  const sections = (space) =>
    space.sidebars
      .map((sidebar, index) => ({ sidebar, index, order: sidebarOrder(space.cards, sidebar.id) }))
      .sort((a, b) => a.order - b.order || a.index - b.index)
      .flatMap(({ sidebar }) =>
        sidebar.sections
          .filter((section) => changed.has(section.surface))
          .map((section) => ({ surface: section.surface, kind: "section", space: space.id, sidebar: sidebar.id, ...offer(saveOf(saves, section.plugin), "section") })),
      );
  const shown = spaces.find((space) => space.shown);
  const all = [...(shown ? [...tabs(shown), ...sections(shown)] : []), ...spaces.filter((space) => space !== shown).flatMap(tabs)];
  const stop = kept == null ? -1 : all.findIndex((question) => question.surface === kept);
  return stop < 0 ? { questions: all, settled: true } : { questions: all.slice(0, stop + 1), settled: false };
}
