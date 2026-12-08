/**
 * The condition of each workbench row of shortcuts.json whose key has cmd, keyed by the exact when text of the row
 * (docs/spec/exposure.md#keyboard-shortcuts). A condition takes the page context of the keydown and holds when its row runs.
 * The keys of this map are the when texts of the rows, and shortcutDispatcher reports a row whose when text has no entry.
 */
// A row without cmd is run by the component that holds its key, so the page never runs it and its entry is never.
const never = () => false;

export const shortcutConditions = {
  "No host chrome (browser build)": (c) => !c.chrome,
  "The project home is shown": (c) => c.inHome,
  "The settings tab is shown": (c) => c.settingsTabShown,
  "The project home is shown and a row is selected; the command gets answer ask": (c) => c.inHome && c.homeRowSelected,
  "The work screen is shown and no text input has focus; the command gets side left": (c) => !c.inHome && !c.textInput,
  "The work screen is shown and no text input has focus; the command gets side right": (c) => !c.inHome && !c.textInput,
  "The work screen is shown and no text input has focus; the command gets side top": (c) => !c.inHome && !c.textInput,
  "The work screen is shown and no text input has focus; the command gets side bottom": (c) => !c.inHome && !c.textInput,
  "A native modal menu is open and has keyboard focus": never,
  "A picker layer is open": never,
  "A picker layer is open; the command gets step -1": never,
  "A picker layer is open; the command gets step 1": never,
  "The notice center is open": never,
  "The project home is shown and a row is selected": never,
  "The project home is shown; the command gets step -1": never,
  "The project home is shown; the command gets step 1": never,
  "The project home search field holds a non-empty query; the command gets an empty query": never,
  "The tab rename field has focus": never,
  "The toast list is open; the command gets open false": never,
  // The settings picker runs Space in its own keydown listener while its list is open (settings-components.js), so the page never runs the row.
  "A settings picker is open and has a highlighted option: Space chooses it and runs the command of the option click, which is core.settings.change for a settings value": never,
};

/**
 * The page context of a keydown (docs/spec/exposure.md#keyboard-shortcuts). homeState is the state of the project home, whose
 * selected is the selected row or null.
 */
export function shortcutContext({ chrome, inHome, settingsTabShown, textInput, homeState }) {
  return {
    chrome: Boolean(chrome),
    inHome,
    settingsTabShown,
    textInput,
    homeRowSelected: homeState.selected !== null,
  };
}
