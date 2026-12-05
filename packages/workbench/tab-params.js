// The parameters of a tab (docs/spec/plugins.md#pluginjson): checked against the plugin's surface.params when a tab
// opens and when its view replaces them, stored with the tab, and checked again when a stored tab opens. Stored parameters are not
// converted. The checks are those of @soksak/plugin-api, which the test host of a view runs as well.
import { checkTabParams, tabParamsProblem } from "@soksak/plugin-api";

export { checkTabParams };

/** The text that a placeholder shows for a stored tab whose params do not match its plugin, or null when they match. */
export function storedParamsProblem(plugin, version, declaration, params) {
  if (params === undefined || params === null) return null;
  const reason = tabParamsProblem(plugin, declaration, params);
  return reason && `${plugin} ${version} 탭의 인자가 선언과 맞지 않습니다: ${reason}`;
}
