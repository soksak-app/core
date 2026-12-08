// The bell of the title bar (docs/spec/notifications.md#bell): the count of unread notices, the error token while an unread notice is a
// warning or an error and the accent otherwise, and the tooltip.
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { registry } from "../exposure.js";
import { createBell } from "../notice-view.js";
import { createNotices } from "../notices.js";

// The bell runs core.notices.toggle, the one command this test needs.
registry.declare("core", { status: [], element: [], commands: [{
  name: "core.notices.toggle", description: "Opens or closes the center.", params: { type: "object", properties: {} }, result: { type: "null" },
}] });

function fixture(t) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  const store = createNotices({ settings: () => "popover", view: globalThis, log: () => {}, onChange: () => {} });
  const bell = createBell(dom.window.document, store);
  return { store, bell, count: () => bell.querySelector(".notice-bell__count") };
}

test("the bell shows the unread count in the accent, and in the error token while an unread notice is a warning or an error", (t) => {
  const { store, bell, count } = fixture(t);
  bell.refresh();
  assert.equal(count().hidden, true, "no number while every notice is read");
  assert.equal(bell.title, "알림 센터");
  store.show({ kind: "info", title: "built" });
  bell.refresh();
  assert.equal(count().textContent, "1");
  assert.equal(bell.dataset.tone, "accent");
  assert.equal(bell.title, "알림 센터, 읽지 않음 1개");
  store.show({ kind: "warning", title: "waits" });
  bell.refresh();
  assert.equal(count().textContent, "2");
  assert.equal(bell.dataset.tone, "problem");
});

// The count is the .tb-n of the design (docs/design/settings-projects-plugins.html line 90) in the tone of the spec, drawn with steps of
// the scale (docs/spec/host-parity.md#the-scale): a pill u-8 high at less u-2 over the corner of the bell, its text at size-caption and
// weight-strong with the padding u-2 and the radius r-1, filled with the accent rail and its text acc-fg, or the error token no while an
// unread problem is shown.
test("the bell count is the design pill in rail, or in no while an unread problem is shown", async () => {
  const { readFile } = await import("node:fs/promises");
  const css = await readFile(new URL("../app.css", import.meta.url), "utf8");
  const declarations = (selector) => {
    const rule = new RegExp(`(?:^|\\n)${selector.replace(/[.[\]="]/g, "\\$&")}\\s*\\{([^}]*)\\}`).exec(css);
    assert.ok(rule, `app.css has no rule ${selector}`);
    return Object.fromEntries(rule[1].split(";").map((item) => item.trim()).filter(Boolean).map((item) => {
      const at = item.indexOf(":");
      return [item.slice(0, at).trim(), item.slice(at + 1).trim()];
    }));
  };
  const count = declarations(".notice-bell__count");
  assert.equal(count.top, "calc(0px - var(--u-2))");
  assert.equal(count.right, "calc(0px - var(--u-2))");
  assert.equal(count["min-width"], "var(--u-8)");
  assert.equal(count.height, "var(--u-8)");
  assert.equal(count["line-height"], "var(--u-8)");
  assert.equal(count.padding, "0 var(--u-2)");
  assert.equal(count["border-radius"], "var(--r-1)");
  assert.equal(count["font-size"], "var(--size-caption)");
  assert.equal(count["font-weight"], "var(--weight-strong)");
  assert.equal(count.background, "var(--rail)");
  assert.equal(count.color, "var(--acc-fg)");
  assert.equal(declarations('.notice-bell[data-tone="problem"] .notice-bell__count').background, "var(--no)");
});

// The values of the count are steps of the scale (docs/spec/host-parity.md#the-scale), each the step nearest to the .tb-n of the
// design, a tie going to the larger step: the height 14 is u-8, the offset 3 is u-2, the padding 3 is u-2, the radius 7 is r-1 at the
// radius 10, and the text 9.5 is size-caption at the size 13. The steps follow the text size and the radius, so the chrome metrics hold
// no value of the count.
test("the values of the bell count are steps of the scale", async () => {
  const { readFile } = await import("node:fs/promises");
  const { scaleOf, nearestStep } = await import("../scale.js");
  const { chrome } = JSON.parse(await readFile(new URL("../workbench.json", import.meta.url), "utf8"));
  const steps = scaleOf({ size: 13, radius: 10 });
  for (const [kind, design, step] of [["u", 14, "u-8"], ["u", 3, "u-2"], ["r", 7, "r-1"], ["size", 9.5, "size-caption"]]) {
    assert.equal(nearestStep(steps, kind, design), step, `the design value ${design} goes to ${step}`);
  }
  assert.deepEqual(Object.keys(chrome).filter((name) => name.startsWith("bell-count-")), []);
});
