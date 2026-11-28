/**
 * The keydown dispatch of the page: the workbench rows of shortcuts.json whose key has cmd (docs/spec/exposure.md#keyboard-shortcuts).
 * shortcutDispatcher reads every such row once, and throws when a row's when text has no condition, so the error names the row at start.
 * The function it returns takes a keydown event and the page context, and returns the command and params of the first row that matches
 * the event and whose condition holds, or null. cmd matches the Command key or the Control key; shift and opt match exactly; a letter key
 * matches the physical key (event.code) and any other key matches event.key.
 */
export function shortcutDispatcher(rows, conditions) {
  const bound = rows
    .filter((row) => row.owner === "workbench" && row.key.split("+").includes("cmd"))
    .map((row) => {
      const condition = conditions[row.when];
      if (typeof condition !== "function") throw new Error(`shortcut ${row.key} has no condition for its when text: ${row.when}`);
      const parts = row.key.split("+");
      const modifiers = parts.slice(0, -1);
      return { row, condition, key: parts[parts.length - 1], shift: modifiers.includes("shift"), opt: modifiers.includes("opt") };
    });
  return function dispatchShortcut(event, context) {
    if (!(event.metaKey || event.ctrlKey)) return null;
    for (const { row, condition, key, shift, opt } of bound) {
      if (shift !== Boolean(event.shiftKey) || opt !== Boolean(event.altKey)) continue;
      const matches = /^[a-z]$/i.test(key) ? event.code === `Key${key.toUpperCase()}` : event.key === key;
      if (!matches || !condition(context)) continue;
      // default: a shortcut row without params runs its command without parameters.
      return { command: row.command, params: row.params ?? {} };
    }
    return null;
  };
}
