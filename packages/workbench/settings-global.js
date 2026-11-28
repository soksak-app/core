import declaration from "./workbench.json" with { type: "json" };

/**
 * The global keys of a workbench declaration: the keys of the setting items with scope "global" in settingsPages, in page order
 * (docs/spec/settings.md#values). The declaration holds no list of them; a declaration with the list settings.global is refused.
 */
export function globalKeysOf(source) {
  if (Object.hasOwn(source.settings, "global")) {
    throw new Error("workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages");
  }
  return source.settingsPages.flatMap((page) => page.sections.flatMap((section) => section.items.filter((item) => item.scope === "global").map((item) => item.key)));
}

/**
 * The global keys that a project setting cannot override (docs/spec/projects.md#persistence). The host decides the window title bar from the
 * textSize of the common settings before the page starts, so the frame scale is global (docs/spec/native-surfaces.md#title-bar-height).
 * The memory saver settings are global because the memory of the application is shared by its projects (docs/spec/settings.md#values).
 */
export const GLOBAL = globalKeysOf(declaration);
