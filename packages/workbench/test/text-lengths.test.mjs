// The length in characters of a tab report, of a notice, of a group, of a card badge, of an account status, of a sidebar set, of a
// setting value, of an address and of the app of a program state counts Unicode scalar values (docs/spec/plugins.md#tab-reports, docs/spec/notifications.md#notices,
// docs/spec/groups.md#commands, docs/spec/groups.md#owned-groups, docs/spec/plugins.md#accounts,
// docs/spec/settings.md#stored-sets-and-links, docs/spec/settings.md#controls, docs/spec/cli.md#opening-an-address,
// docs/spec/program-state.md#value): each limit and
// each cut of docs/spec/cases/text-lengths.json, on the checks of the page and of the plugin SDK.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { checkNotice, checkReferences, itemText, labelText, validateSidebars } from "@soksak/plugin-api";
import { installExposure } from "../exposure.js";
import { createNotices } from "../notices.js";
import { beginSettings, setPluginSettings } from "../settings.js";
import { Soksak } from "soksak";
import { badgeText, groupName, isGroupRequest, readGroupTree } from "../group-tree.js";
import { createErrorDisplay } from "../shown-errors.js";
import { updateSet } from "../sidebar-sets.js";
import { refusalText, reportError, reportFooter, reportTitle } from "../tab-reports.js";
import { urlRefusal } from "../url-open.js";
import { statusReason } from "../accounts.js";
import { programValue } from "../activity.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));
const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/text-lengths.json", import.meta.url), "utf8"));
const wide = cases.character;

// A plugin with a Text, an address and a Folder setting, whose values the settings of the page and the environment check of the SDK
// read (docs/spec/settings.md#controls). The page takes the declarations of plugins before its settings begin.
const probe = {
  maker: "soksak", id: "probe", name: "Probe", description: "Sample.", surface: { composition: { kind: "view", page: "ui/page.html" } },
  mark: "P", icon: "<svg></svg>",
  settings: [{ id: "probe", label: "Probe", description: "Probe settings.", sections: [{ id: "main", label: "Main", items: [
    { component: "Text", label: "Text", key: "text", kind: "text", maxLength: 40, default: "a" },
    { component: "Text", label: "Address", key: "address", kind: "address", default: "" },
    { component: "Folder", label: "Folder", key: "folder", default: "~/x", command: "probe.choose" },
  ] }] }],
};
setPluginSettings([probe]);
// The checks of the value of the setting key: the stored settings that the page begins with, and the environment of the SDK.
const settingValue = (key) => [
  (text) => beginSettings({ common: { [`probe.${key}`]: text }, projects: [] }, null),
  (text) => checkReferences({ settings: { probe: { [key]: text } }, workspace: { grid: { root: { card: "main", tabs: [] } } } }, [probe]),
];
// The text of count characters of a limit: its prefix, then the character.
const textOf = (limit, character, count) => `${limit.prefix ?? ""}${character.repeat(count - [...(limit.prefix ?? "")].length)}`;

// A stored layout whose root is the group card-3 of card-1 and card-2, owned by the tab tab-1 with the choices choices
// (docs/spec/groups.md#storage).
const ownedLayout = (choices) => ({
  state: { root: { box: "card-3", data: { name: "g", leader: "card-1", owner: "tab-1", choices }, inner: { cut: "x", kids: [
    { share: 0.5, node: { card: "card-1" } }, { share: 0.5, node: { card: "card-2" } },
  ] } } },
  leader: "card-3", lastCard: 3,
});

// refuseReason throws the reason of a refusal, and returns for null.
const refuseReason = (reason) => { if (reason !== null) throw new Error(reason); };

// The check of each limit: it returns normally for an accepted text and throws for a refused one.
const store = createNotices({ settings: () => false, view: globalThis, log: () => {} });
const checks = {
  "tab.title": [(text) => reportTitle("tab-lengths", text)],
  "tab.footer": [(text) => reportFooter("tab-lengths", text)],
  "tab.error": [(text) => reportError("tab-lengths", text)],
  "notice.title": [(text) => checkNotice({ kind: "info", title: text }), (text) => store.show({ kind: "info", title: text })],
  "notice.text": [(text) => checkNotice({ kind: "info", title: "t", text }), (text) => store.show({ kind: "info", title: "t", text })],
  "notice.action.label": [(text) => checkNotice({ kind: "info", title: "t", action: { label: text, command: "core.app.quit" } })],
  // The name that core.group.rename and a group of core.layout.plan take, and the request of core.group.create.
  "group.name": [(text) => groupName(text)],
  "group.request": [(text) => { if (!isGroupRequest(text)) throw new Error(`refused request of ${[...text].length} characters`); }],
  // A name of the choices of a stored owned group, which the reading of the stored layout checks, and the text of core.card.badge.
  "group.choices": [(text) => readGroupTree(ownedLayout([text, "b"]), { gap: 12, minWidth: 40, minHeight: 40, head: 30 },
    new Soksak(undefined, { gap: 12, minWidth: 40, minHeight: 40, width: 1200, height: 800 }))],
  "card.badge": [(text) => badgeText(text)],
  // The source of a login and the label of a usage line that the status program of an account prints (docs/spec/plugins.md#accounts).
  "account.source": [(text) => refuseReason(statusReason({ login: true, source: text, until: null, usage: [] }))],
  "account.usage.label": [(text) => refuseReason(statusReason({ login: null, source: null, until: null, usage: [{ label: text, used: 0, resets: null }] }))],
  // The title of a sidebar set that core.settings.sets.update changes and that the check of the stored sets reads.
  "settings.set.title": [
    (text) => updateSet([{ id: "set-1", title: "t", sections: [], layout: "list" }], "set-1", { title: text }),
    (text) => validateSidebars({ sets: [{ id: "set-1", title: text, sections: [], layout: "list" }], links: [] }, "lengths"),
  ],
  "settings.value.text": settingValue("text"),
  "settings.value.address": settingValue("address"),
  "settings.value.folder": settingValue("folder"),
  // The address of core.url.open (docs/spec/cli.md#opening-an-address).
  "url.open": [(text) => { if (urlRefusal(text) !== null) throw new Error(urlRefusal(text)); }],
  // The app of a program state value (docs/spec/program-state.md#value).
  "program.app": [(text) => refuseReason(programValue({ state: "idle", pid: null, app: text }).problem)],
};
// The limits that the host libraries hold and the page does not: the URL that the host opens and the URL of a deep link; and the head
// title of a core page, which the manifest reader of the SDK checks with its core option (packages/plugin-api/test/core-declarations.test.mjs);
// and the description of the agent skill and a description of a registry index, which sok checks (packages/sok/go/src/text_lengths_test.go); and the label of a tab state entry, which the host stores.
const HOST_LIMITS = ["notifications.request.title", "notifications.request.body", "url.link", "url.deep-link", "settings.page.title", "skill.description", "registry.description",
  "tab.state.label"];

test("each limit of a tab report and of a notice counts Unicode scalar values", () => {
  const limits = cases.limits.filter((limit) => !HOST_LIMITS.includes(limit.name));
  assert.deepEqual(limits.map((limit) => limit.name).sort(), Object.keys(checks).sort(), "a limit of the case has no check here");
  for (const limit of limits) {
    const { name, min, max } = limit;
    for (const [index, check] of checks[name].entries()) {
      const where = `${name} check ${index}`;
      for (const character of ["a", wide]) {
        assert.doesNotThrow(() => check(textOf(limit, character, max)), `${where} refuses ${max} of ${character}`);
        assert.throws(() => check(textOf(limit, character, max + 1)), `${where} accepts ${max + 1} of ${character}`);
      }
      if (min > 0) assert.throws(() => check("a".repeat(min - 1)), `${where} accepts ${min - 1} characters`);
    }
  }
});

test("the cut of a refused operation of a tab keeps whole scalar values", () => {
  for (const { prefix, count, keep } of cases["refusals"]) {
    const shown = refusalText(prefix, wide.repeat(count));
    assert.equal(shown, `${prefix}${wide.repeat(keep)}${keep < count ? "…" : ""}`, `a cause of ${count} characters`);
  }
});

test("the title and the text of an error line count scalar values", (t) => {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  beginSettings({ common: {}, projects: [] }, null);
  for (const { count, title, text } of cases["errorLines"]) {
    const notices = createNotices({ settings: () => false, view: globalThis, log: () => {} });
    const display = createErrorDisplay(dom.window.document, notices);
    display.show(wide.repeat(count), "", "lengths");
    const [entry] = notices.status().entries;
    assert.equal(entry.title, wide.repeat(title), `the title of a line of ${count} characters`);
    assert.equal(entry.text, wide.repeat(text), `the text of a line of ${count} characters`);
    display.withdraw("lengths");
  }
});

// The text of an element item of a window snapshot keeps its first characters, Unicode scalar values (docs/spec/exposure.md#window-snapshot).
test("the text of an element item of a window snapshot is cut at whole scalar values", () => {
  for (const { count, keep } of cases["elementTexts"]) {
    for (const character of ["a", wide]) {
      assert.equal(itemText(character.repeat(count)), character.repeat(keep), `${count} of ${character}`);
    }
  }
});

// The label of an element of the audit is trimmed and cut to its first 40 characters, a character being a Unicode scalar value
// (docs/spec/exposure.md#user-interface), so a character outside the basic plane takes one of the 40.
test("the label of an element of the audit is cut at 40 characters", () => {
  assert.ok(cases["labelTexts"].length > 0, "text-lengths.json holds no labelTexts");
  for (const { count, keep } of cases["labelTexts"]) {
    for (const character of ["a", wide]) {
      assert.equal(labelText(`  ${character.repeat(count)}  `), character.repeat(keep), `${count} of ${character}`);
    }
  }
});
