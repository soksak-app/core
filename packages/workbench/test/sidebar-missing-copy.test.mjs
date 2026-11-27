// The sidebar missing-plugin note shows the design text: the plugin name and the count of its missing sections in the set, once per plugin
// (settings-36 11, missingNote). The design names the plugin without its id.
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { missingLineNode } from "../missing-plugins.js";

test("the sidebar missing note names the plugin and counts its missing sections in the design text", () => {
  const dom = new JSDOM("<body></body>");
  const group = { id: "agents", name: "Agents", sections: ["agents.a", "agents.b"], state: "absent", latest: null };
  const line = missingLineNode(dom.window.document, group, { sidebar: true });
  assert.equal(line.querySelector(".missing-line__text").textContent, "Agents 플러그인이 없어 섹션 2개를 못 보여 준다");
});
