import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The core settings pages match the design (docs/design/settings-projects-plugins.html, mode 6) and the spec (docs/spec/settings.md, docs/spec/notifications.md):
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

test("the installed plugins page is named 설치됨 in the menu, and its title is the PluginHead label", () => {
  assert.equal(page("installed").label, "설치됨");
  assert.equal(section("installed", "installed").items[0].label, "설치된 플러그인");
});

test("the plugin browse page is named 찾아보기 and its description names the categories", () => {
  assert.equal(page("browse").label, "찾아보기");
  assert.equal(page("browse").description, "카탈로그 <N>개. 분류를 고르고, 하나를 누르면 설치 전에 자세히 본다.");
});
