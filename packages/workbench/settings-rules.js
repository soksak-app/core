// The rules of a declared section, shared by the renderers of core pages: the line of the first violated rule and its fix button
// (docs/spec/settings.md#controls). A rule is checked over the shown values, and the error is shown in the tab error display.
import { button as componentButton } from "./settings-components.js";
import { hideTabError, showTabError } from "./settings-errors.js";
import { shownValue, writeScope } from "./settings-state.js";

/**
 * The after-row elements of a declared section with rules: the fix button of its first violated rule, or none. The error is shown in the
 * tab error display under the section, and hidden when no rule is violated.
 */
export function ruleAfter(item) {
  const after = [];
  const where = `settings ${item.id}`;
  const failed = item.rules.map((rule) => ruleError(item, rule)).find((error) => error !== null);
  if (failed) {
    showTabError(where, failed.message);
    if (failed.fix !== null) after.push(componentButton({ label: "범위 안으로 맞추기",
      expose: "core.settings-tab.fix", command: "core.settings.change", params: { key: failed.fix.key, value: failed.fix.value, scope: writeScope() }, key: failed.fix.key, variant: "secondary", size: "sm",
    }));
  } else hideTabError(where);
  return after;
}

/** The declared Slider item of a key of a size rule; a rule that names another item is an error. */
function sizeItem(item, key) {
  const def = item.items.find((candidate) => candidate.key === key && candidate.component === "Slider");
  if (def === undefined) throw new Error(`rule names ${key}, which is no Slider item of section ${item.id}`);
  return def;
}

/**
 * The error of one declared rule over the shown values, or null: `minBelowMax` for a minimum that is not below its maximum, `inRange` for a
 * value outside the range of a non-empty range (docs/spec/settings.md#layout-values).
 */
function ruleError(item, rule) {
  if (rule.rule === "minBelowMax") {
    const min = sizeItem(item, rule.min);
    const max = sizeItem(item, rule.max);
    const lo = shownValue(rule.min);
    const hi = shownValue(rule.max);
    if (lo < hi) return null;
    return { message: `${min.label}(${lo}${min.unit})이 ${max.label}(${hi}${max.unit})보다 작아야 한다.`, fix: null };
  }
  if (rule.rule === "inRange") {
    const def = sizeItem(item, rule.key);
    const lo = shownValue(rule.min);
    const hi = shownValue(rule.max);
    const value = shownValue(rule.key);
    if (lo >= hi || (value >= lo && value <= hi)) return null;
    const cut = Math.min(hi, Math.max(lo, value));
    const fix = rule.fix === true ? { key: rule.key, value: cut } : null;
    return { message: `${def.label} ${value}${def.unit}가 범위 ${lo}–${hi}${def.unit} 밖이다.`, fix };
  }
  throw new Error(`section ${item.id} has the unknown rule ${rule.rule}`);
}
