// The component set of the settings tab (docs/spec/settings.md#controls): each component is built once from the markup and the CSS of the
// settings design, on the tokens of workbench.json, carries its element name and runs its declared command through the shared binder.
// The stylesheets of index.html are applied in their order, and the rules that reach each component are read from the document.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
await startSettingsTab(null);
for (const link of document.querySelectorAll('link[rel="stylesheet"]')) {
  const style = document.createElement("style");
  style.textContent = readFileSync(new URL(`../${link.getAttribute("href")}`, import.meta.url), "utf8");
  link.replaceWith(style);
}
const sc = await import("../settings-components.js");
// The components draw inside the container of the tab, where the stylesheet of the tab applies.
const tab = document.getElementById("settingsTab");
const place = (el) => { tab.replaceChildren(el); return el; };
const style = (el) => getComputedStyle(el);
const sides = (s, name) => ["Top", "Right", "Bottom", "Left"].map((side) => s[`${name}${side}`]);

test("the tokens of the components are the lengths of the design", () => {
  const names = ["set-r", "set-r-in", "set-r-chip", "set-r-pill", "set-text", "set-text-sm", "set-text-help", "set-text-xs", "set-text-chip-badge",
    "set-btn-pad", "set-btn-gap", "set-toggle-w", "set-toggle-h", "set-knob", "set-knob-inset", "set-seg-pad", "set-seg-b-pad", "set-seg-b-gap",
    "set-badge-h", "set-badge-pad", "set-chip-h", "set-chip-gap", "set-chip-rm-pad", "set-chip-x", "set-chip-badge-h", "set-chip-badge-pad"];
  assert.deepEqual(names.map((name) => chrome[name]), ["6px", "4px", "5px", "10px", "12.5px", "12px", "11.5px", "11px", "10px", "12px", "6px",
    "34px", "20px", "14px", "3px", "2px", "10px", "5px", "20px", "7px", "24px", "5px", "3px", "18px", "16px", "5px"]);
  assert.equal(chrome["field-h"], "28px");
  assert.equal(chrome["button-sm-h"], "24px");
});

test("Button has the variants and the sizes of the design and runs its command", () => {
  const primary = place(sc.button({ label: "모두 설치", variant: "primary", command: "core.settings.open" }));
  assert.equal(primary.dataset.expose, "core.settings-tab.button");
  assert.equal(primary.dataset.variant, "primary");
  assert.equal(primary.dataset.command, "core.settings.open");
  const s = style(primary);
  assert.equal(s.height, "var(--field-h)");
  assert.deepEqual(sides(s, "padding"), ["0px", "var(--set-btn-pad)", "0px", "var(--set-btn-pad)"]);
  assert.equal(s.borderRadius, "var(--set-r)");
  assert.equal(s.fontSize, "var(--set-text)");
  assert.equal(s.fontWeight, "500");
  assert.equal(s.gap, "var(--set-btn-gap)");
  const small = place(sc.button({ label: "작게", size: "sm", command: "core.settings.open" }));
  assert.equal(small.dataset.variant, "secondary", "the default variant is secondary");
  assert.equal(style(small).height, "var(--button-sm-h)");
  assert.deepEqual(sides(style(small), "padding"), ["0px", "var(--space-2)", "0px", "var(--space-2)"]);
  assert.equal(style(small).fontSize, "var(--set-text-sm)");
  const icon = place(sc.button({ label: "설정", icon: "settings-diag", command: "core.settings.open", iconOnly: true }));
  assert.equal(icon.getAttribute("aria-label"), "설정");
  assert.equal(icon.title, "설정");
  assert.equal(icon.textContent, "", "an icon-only button shows its label only as its name");
  assert.equal(style(icon).width, "var(--field-h)");
  for (const variant of ["ghost", "danger"]) {
    assert.equal(place(sc.button({ label: variant, variant, command: "core.settings.open" })).dataset.variant, variant);
  }
  assert.throws(() => sc.button({ label: "x", variant: "loud", command: "core.settings.open" }), /button variant loud is not one of/);
});

test("Toggle is the switch of the design and runs its command with the other state", () => {
  const on = place(sc.toggle({ key: "dim", now: true, label: "흐리게" }));
  assert.equal(on.getAttribute("role"), "switch");
  assert.equal(on.getAttribute("aria-checked"), "true");
  assert.equal(on.dataset.expose, "core.settings-tab.set");
  assert.equal(on.dataset.command, "core.settings.change");
  assert.equal(JSON.parse(on.dataset.params).value, false, "the press of an on switch sets off");
  const s = style(on);
  assert.deepEqual([s.width, s.height, s.borderRadius], ["var(--set-toggle-w)", "var(--set-toggle-h)", "var(--set-r-pill)"]);
});

test("Segmented holds its segments in one box of the field height", () => {
  const seg = place(sc.segmented({ key: "mode", options: [["dark", "어두움"], ["light", "밝음"]], now: "dark" }));
  assert.equal(seg.dataset.expose, "core.settings-tab.segmented");
  const s = style(seg);
  assert.equal(s.height, "var(--field-h)");
  assert.deepEqual(sides(s, "padding"), Array(4).fill("var(--set-seg-pad)"));
  assert.equal(s.gap, "var(--set-seg-pad)");
  const buttons = [...seg.children];
  assert.deepEqual(buttons.map((b) => [b.textContent, b.dataset.expose, b.getAttribute("aria-pressed")]), [["어두움", "core.settings-tab.choice", "true"], ["밝음", "core.settings-tab.choice", "false"]]);
  assert.deepEqual(sides(style(buttons[0]), "padding"), ["0px", "var(--set-seg-b-pad)", "0px", "var(--set-seg-b-pad)"]);
  assert.equal(style(buttons[0]).fontWeight, "600", "the chosen segment is not bold");
  assert.throws(() => sc.segmented({ key: "mode", options: [["a", "A"]], now: "a" }), /Segmented takes 2 or 3 values/);
});

test("Badge has the height and the tone of the design", () => {
  const warn = place(sc.badge({ text: "다름", tone: "warn", icon: "badge-warn" }));
  assert.equal(warn.dataset.expose, "core.settings-tab.badge");
  assert.equal(warn.dataset.tone, "warn");
  assert.ok(warn.querySelector("svg"), "the badge has no icon");
  const s = style(warn);
  assert.deepEqual([s.height, s.borderRadius, s.fontSize, s.fontWeight], ["var(--set-badge-h)", "var(--set-r-pill)", "var(--set-text-xs)", "600"]);
  assert.deepEqual(sides(s, "padding"), ["0px", "var(--set-badge-pad)", "0px", "var(--set-badge-pad)"]);
  assert.throws(() => sc.badge({ text: "x", tone: "loud" }), /badge tone loud is not one of/);
});

test("Chip has the height of the design, and a removable chip its remove button", () => {
  const plain = place(sc.chip({ text: "DOM" }));
  assert.equal(plain.dataset.expose, "core.settings-tab.value-chip");
  assert.deepEqual([style(plain).height, style(plain).borderRadius, style(plain).fontSize], ["var(--set-chip-h)", "var(--set-r-chip)", "var(--set-text-help)"]);
  const removable = place(sc.chip({ text: "네트워크", remove: { command: "core.settings.open", params: {} } }));
  const x = removable.querySelector("button");
  assert.equal(x.getAttribute("aria-label"), "네트워크 빼기");
  assert.equal(x.dataset.command, "core.settings.open");
  assert.equal(style(removable).paddingRight, "var(--set-chip-rm-pad)");
  assert.deepEqual([style(x).width, style(x).height], ["var(--set-chip-x)", "var(--set-chip-x)"]);
  const missing = place(sc.chip({ text: "파일 트리", missing: "files(files) 플러그인 필요" }));
  assert.ok(missing.classList.contains("set-chip--missing"), "the chip of a missing section is not marked");
  assert.equal(missing.title, "files(files) 플러그인 필요");
  assert.equal(style(missing).borderStyle, "dashed");
});
