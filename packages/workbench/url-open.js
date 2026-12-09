// The address and the target of core.url.open (docs/spec/cli.md#opening-an-address). The cases of docs/spec/cases/url-open.json state
// both rules for the main page, the mygo workbench and sok in Go and in Rust. This module reads no document and no other module.

const SIDES = ["right", "left", "bottom", "top"];
// The longest address in characters, Unicode scalar values (docs/spec/text-limits.md#unit).
const MAX_URL = 8192;

/**
 * The refusal of an address, or null for an absolute http or https address of at most 8192 characters with a host and without a space or
 * a control character.
 */
export function urlRefusal(url) {
  const refused = `${url} is not an http or https address`;
  if (typeof url !== "string" || [...url].length > MAX_URL || /[\s\u0000-\u001f\u007f]/.test(url)) return refused;
  const scheme = /^https?:\/\//i.exec(url);
  if (scheme === null) return refused;
  // The host is the text after the scheme up to the first /, ? or #, and it is not empty.
  const host = url.slice(scheme[0].length).split(/[/?#]/, 1)[0];
  return host === "" ? refused : null;
}

/** The place of one place text, {card, side}, with card caller for the card of the caller, or null for a text that is no place. */
function placeOf(text, refuse) {
  if (text === "tab") return { card: "caller", side: null };
  if (text.startsWith("card:") && text.length > "card:".length) return { card: text.slice("card:".length), side: null };
  if (text.startsWith("split:")) {
    const side = text.slice("split:".length);
    if (!SIDES.includes(side)) throw refuse(`${side} is not right, left, bottom or top`);
    return { card: "caller", side };
  }
  return null;
}

/**
 * The target of core.url.open as {where, place, plugin}: where is modal or tab, place is {card, side} (the place of the open-as-tab control for a
 * modal, split:right without tab=), and plugin is the plugin that plugin= names, or null. An absent or empty target is modal. A target
 * outside the grammar throws `target <value>: <reason>`.
 */
export function parseUrlTarget(target) {
  // default: an absent target is the empty target, which is modal.
  const text = target ?? "";
  if (typeof text !== "string") throw new Error(`target ${JSON.stringify(target)}: the target is a text`);
  const refuse = (reason) => new Error(`target ${text}: ${reason}`);
  const [where, ...options] = text === "" ? ["modal"] : text.split(",");
  let place = null;
  if (where !== "modal") {
    place = placeOf(where, refuse);
    if (place === null) throw refuse(`${where} is not modal, tab, card:<id> or split:<side>`);
  }
  let tab = null;
  let plugin = null;
  const given = new Set();
  for (const option of options) {
    const equals = option.indexOf("=");
    const name = equals < 0 ? option : option.slice(0, equals);
    const value = equals < 0 ? "" : option.slice(equals + 1);
    if (name === "tab" && equals >= 0) {
      if (given.has("tab")) throw refuse("option tab is given twice");
      tab = placeOf(value, refuse);
      if (tab === null) throw refuse(`option ${option} is not tab=<place> or plugin=<id>`);
      given.add("tab");
    } else if (name === "plugin" && value !== "") {
      if (given.has("plugin")) throw refuse("option plugin is given twice");
      plugin = value;
      given.add("plugin");
    } else {
      throw refuse(`option ${option} is not tab=<place> or plugin=<id>`);
    }
  }
  if (tab !== null && where !== "modal") throw refuse("tab= applies to modal only");
  // default: a modal without tab= becomes a tab right of the card of its caller.
  if (where === "modal") return { where, place: tab ?? { card: "caller", side: "right" }, plugin };
  return { where: "tab", place, plugin };
}
