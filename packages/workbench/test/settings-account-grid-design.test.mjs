// The account list of the group Accounts draws the grid of the design docs/design/settings-projects-plugins.html (docs/spec/settings.md#plugin-page):
// .acct-list, a box of the rule border and corner 8, holds the rows .acct-row, each one line of the grid 110px 70px minmax(0,1fr) auto,
// gap 10, padding 6 6 6 10, on the background with a rule line between two rows; .acct-add, under the list, holds the field, the kind
// select of 110 and the button Add in one line 6 apart, the field taking the rest. The rules are read from settings.css and the tokens
// from workbench.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { accountList, instantText } from "../settings-account-list.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const workbench = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const RULES = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].map(([, list, body]) => ({ list: list.split(",").map((s) => s.trim()), body }));

/** The declarations of every rule whose selector list holds selector, joined. */
function own(selector) {
  return RULES.filter((rule) => rule.list.includes(selector)).map((rule) => rule.body).join(";");
}

function declares(selector, property, value) {
  const pattern = new RegExp(`(^|[;\\s])${property}:\\s*${value.replace(/[()]/g, "\\$&")}\\s*(;|$)`);
  assert.match(own(selector), pattern, `${selector} does not declare ${property}: ${value}`);
}

test("the tokens of the account grid hold the measures of the design", () => {
  const chrome = workbench.chrome;
  assert.deepEqual(
    ["set-account-id-w", "set-account-cli-w", "set-account-pad-y", "set-account-pad-end", "set-account-add-gap", "set-account-kind-w"].map((name) => chrome[name]),
    ["110px", "70px", "6px", "6px", "6px", "110px"],
  );
  assert.equal(chrome["set-slider-gap"], "10px", "the gap of the grid is the gap of .acct-row");
  assert.equal(chrome["set-input-pad"], "10px", "the start padding of a row is the padding of .acct-row");
});

test("an account row is one line of the grid .acct-row on the background under a rule line", () => {
  declares(".set-account", "display", "grid");
  declares(".set-account", "grid-template-columns", "var(--set-account-id-w) var(--set-account-cli-w) minmax(0, 1fr) auto");
  declares(".set-account", "align-items", "center");
  declares(".set-account", "gap", "var(--set-slider-gap)");
  declares(".set-account", "padding", "var(--set-account-pad-y) var(--set-account-pad-end) var(--set-account-pad-y) var(--set-input-pad)");
  declares(".set-account", "border-top", "var(--bw) solid var(--rule)");
  declares(".set-account", "background", "var(--bg)");
  declares(".set-account:first-child", "border-top", "0");
});

test("the list is the box .acct-list, and the new account line .acct-add stands in one line with the field taking the rest", () => {
  declares(".set-accounts-list", "border", "var(--bw) solid var(--rule)");
  declares(".set-accounts-list", "border-radius", "var(--set-status-r)");
  declares(".set-accounts-list", "overflow", "hidden");
  declares(".set-accounts", "display", "flex");
  declares(".set-accounts", "flex-direction", "column");
  declares(".set-accounts", "gap", "var(--space-2)");
  declares(".set-account-add", "display", "flex");
  declares(".set-account-add", "gap", "var(--set-account-add-gap)");
  declares(".set-account-add > :first-child", "flex", "1 1 0");
});

const COMMANDS = ["core.accounts.add", "core.accounts.remove", "core.accounts.login", "core.accounts.login-cancel", "core.accounts.logout"];
const account = (fields) => ({ id: "work", kind: "claude", login: false, until: null, source: null, running: false, usage: [], error: null, ...fields });

function list(t, accounts) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  return accountList({ plugin: "agents", accounts, kinds: [{ value: "claude", label: "Claude Code" }], commands: COMMANDS,
    params: (item) => ({ plugin: "agents", id: item.id }), draft: { id: "", kind: null } });
}

test("an account row holds the four cells of the grid: identifier, CLI, login state with its captions, and buttons", (t) => {
  const { rows } = list(t, [account({ login: true, until: "2026-12-01T09:00:00+09:00", usage: [{ label: "5시간", used: 42, resets: null }] }), account({ id: "home" })]);
  for (const row of rows) {
    assert.deepEqual([...row.children].map((cell) => cell.className), ["set-account__name", "set-account__kind", "set-account__state", "set-account__buttons"]);
  }
  const [inside, outside] = rows.map((row) => row.querySelector(".set-account__state"));
  assert.deepEqual([...inside.querySelectorAll(".set-badge, .set-caption")].map((el) => el.textContent), ["로그인됨", `${instantText("2026-12-01T09:00:00+09:00")}까지`, "5시간 42%"]);
  assert.ok(outside.querySelector('[data-command="core.accounts.login"]'), "the button 로그인 stands in the state cell, as in .acct-st");
  assert.deepEqual([...rows[0].querySelector(".set-account__buttons").children].map((el) => el.dataset.command), ["core.accounts.logout", "core.accounts.remove"]);
});

test("the new account line holds the field, the kind select and the button 추가 as its own children", (t) => {
  const { fresh } = list(t, []);
  assert.equal(fresh.className, "set-account-add");
  // The select is a box whose trigger carries the element name, so a child names the element it is or holds.
  const named = (el) => (el.dataset.expose ? el.dataset.expose : el.querySelector("[data-expose]")?.dataset.expose);
  assert.deepEqual([...fresh.children].map(named), ["core.settings-tab.account-id", "core.settings-tab.account-kind", "core.settings-tab.account-add"]);
});

/** The specificity of one selector as [ids, classes, types], counting attributes and pseudo-classes as classes. */
function specificity(selector) {
  const bare = selector.replace(/::[\w-]+/g, " ");
  const ids = (bare.match(/#[\w-]+/g) ?? []).length;
  const classes = (bare.match(/\.[\w-]+|\[[^\]]*\]|:(?!not\b|is\b|where\b|has\b)[\w-]+/g) ?? []).length;
  const types = (bare.replace(/\[[^\]]*\]|\.[\w-]+|#[\w-]+|:[\w-]+(\([^)]*\))?/g, " ").match(/[a-z][\w-]*/gi) ?? []).length;
  return [ids, classes, types];
}

/** The value of property that the cascade of settings.css gives el: the declaration of the most specific matching selector, the later on a tie. */
function cascaded(el, property) {
  let best = null;
  RULES.forEach((rule, order) => {
    const pattern = new RegExp(`(?:^|;)\\s*${property}:\\s*([^;]+?)\\s*(?:;|$)`);
    const value = rule.body.match(pattern)?.[1];
    if (value === undefined) return;
    for (const selector of rule.list) {
      let hit = false;
      try { hit = selector !== "" && el.matches(selector); } catch { hit = false; }
      if (!hit) continue;
      const rank = [...specificity(selector), order];
      const first = best === null ? -1 : rank.findIndex((n, i) => n !== best.rank[i]);
      if (best === null || (first >= 0 && rank[first] > best.rank[first])) best = { rank, value };
    }
  });
  return best?.value ?? null;
}

test("in the new account line the kind select keeps the 110 of the design and the field takes the rest, against the full width of a field and a select", (t) => {
  const { fresh } = list(t, []);
  const [field, kind, add] = fresh.children;
  assert.equal(cascaded(kind, "width"), "var(--set-account-kind-w)", "the kind select is as wide as the select of .acct-add");
  assert.equal(cascaded(kind, "flex"), "none", "the kind select neither grows nor shrinks");
  assert.equal(cascaded(field, "flex"), "1 1 0", "the field takes the rest of the line");
  assert.notEqual(cascaded(add, "flex"), "1 1 0");
});
