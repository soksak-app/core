import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The core settings pages match the design (settings-36 11.html, mode 6) and the spec (docs/spec/settings.md, docs/spec/notifications.md):
// each test states the label, the description and the sections that one page declares.
const core = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

const page = (id) => {
  const found = core.settingsPages.find((entry) => entry.id === id);
  assert.ok(found, `page ${id} is declared`);
  return found;
};
const section = (pageId, sectionId) => {
  const found = page(pageId).sections.find((entry) => entry.id === sectionId);
  assert.ok(found, `section ${sectionId} of page ${pageId} is declared`);
  return found;
};

test("the 동작 page's 알림 group has the description of the notifications spec", () => {
  assert.equal(
    section("behavior", "notices").description,
    "알림은 세 곳에 나온다: 카드 상태줄(그 카드의 알림), 토스트(앱 알림), 알림 센터(전부).",
  );
});

