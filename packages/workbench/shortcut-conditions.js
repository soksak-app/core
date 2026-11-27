/**
 * The condition of each workbench row of shortcuts.json whose key has cmd, keyed by the exact when text of the row
 * (docs/spec/exposure.md#keyboard-shortcuts). A condition takes the page context of the keydown and holds when its row runs.
 * The keys of this map are the when texts of the rows, and shortcutDispatcher reports a row whose when text has no entry.
 */
export const shortcutConditions = {
  "No host chrome (browser build)": (c) => !c.chrome,
  "The project home is shown": (c) => c.inHome,
  "The settings tab is shown": (c) => c.settingsTabShown,
  "The project home is shown, a row is selected and no form field has focus; the command gets answer ask": (c) => c.inHome && c.homeRowSelected && !c.homeForm,
  "The work screen is shown and no text input has focus; the command gets side left": (c) => !c.inHome && !c.textInput,
  "The work screen is shown and no text input has focus; the command gets side right": (c) => !c.inHome && !c.textInput,
  "The work screen is shown and no text input has focus; the command gets side top": (c) => !c.inHome && !c.textInput,
  "The work screen is shown and no text input has focus; the command gets side bottom": (c) => !c.inHome && !c.textInput,
};
