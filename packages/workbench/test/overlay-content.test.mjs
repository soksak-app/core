// A content update of a modal document keeps unchanged operation elements in the document (docs/spec/exposure.md). If an update between a press and a release
// removes the pressed element from the document, WebKit does not send a click (F66.2).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { updateContent } from "../overlay-content.js";

const html = (title, checked) => `<header class="head"><h2>${title}</h2></header>` +
  `<section data-scroll-key="general"><button type="button" data-command="core.settings.section" data-params='{"section":"general"}'>일반</button>` +
  `<label><input type="checkbox" data-command="core.settings.change"${checked ? " checked" : ""}> 사용</label></section>`;

test("an update keeps the controls of the dialog in the document and applies the changed values", () => {
  const dom = new JSDOM("<body><div id=root></div></body>");
  const root = dom.window.document.getElementById("root");
  updateContent(root, html("설정", false));
  const button = root.querySelector("button");
  const box = root.querySelector("input");
  updateContent(root, html("환경설정", true));
  assert.ok(button.isConnected, "an update took the button out of the document");
  assert.ok(box.isConnected, "an update took the checkbox out of the document");
  assert.equal(root.querySelector("h2").textContent, "환경설정");
  assert.equal(box.checked, true, "the update did not apply the new checked state");
  const reference = dom.window.document.createElement("div");
  reference.innerHTML = html("환경설정", true);
  assert.equal(root.innerHTML, reference.innerHTML, "the updated dialog differs from the sent content");
  dom.window.close();
});

test("an update replaces an element whose kind or command changed", () => {
  const dom = new JSDOM("<body><div id=root></div></body>");
  const root = dom.window.document.getElementById("root");
  updateContent(root, `<button data-command="a">A</button><p>x</p>`);
  const first = root.querySelector("button");
  updateContent(root, `<button data-command="b">B</button><span>y</span>`);
  assert.equal(first.isConnected, false, "a control bound to another command kept its node");
  assert.equal(root.innerHTML, `<button data-command="b">B</button><span>y</span>`);
  dom.window.close();
});

test("the elements of a modal document are reported in document order with their rectangles", async () => {
  const { exposedElements } = await import("../overlay-content.js");
  const dom = new JSDOM('<div id="root" data-expose="core.root"><button data-expose="core.item"></button><span></span><button data-expose="core.item"></button></div>');
  const root = dom.window.document.getElementById("root");
  let y = 0;
  for (const element of [root, ...root.querySelectorAll("[data-expose]")]) {
    const top = y;
    element.getBoundingClientRect = () => ({ left: 1, top, width: 2, height: 3 });
    y += 10;
  }
  assert.deepEqual(exposedElements(root), [
    { name: "core.root", x: 1, y: 0, width: 2, height: 3 },
    { name: "core.item", x: 1, y: 10, width: 2, height: 3 },
    { name: "core.item", x: 1, y: 20, width: 2, height: 3 },
  ]);
});

// A Select is one component in the main document and in the copy of a native modal (docs/spec/native-modals.md): the copy holds only the
// markup, so the box carries its options, attachSelects gives every box of the copy the behavior of formSelect, and a choice sets the
// value of the box and fires change, which the copy answers to the page as the value of its data-set. An update of the copy keeps the
// list that the copy opened, an element that the copy adds itself (data-local).
test("a Select of a modal copy opens from its markup, answers its choice and stays open over an update", async () => {
  const { formSelect, attachSelects } = await import("../components-form.js");
  const { onAnswer } = await import("../card.js");
  const main = new JSDOM("<body></body>");
  const options = [["all", "all"], ["warn", "warn", "경고 이상"], ["error", "error"]];
  const { wrap, box } = formSelect(main.window.document, { options, now: "all", label: "level", chevron: "<svg></svg>", check: "<svg></svg>",
    gap: 4, edge: 8, choose: () => {} });
  box.dataset.set = "level";
  const markup = wrap.outerHTML;
  main.window.close();

  const copy = new JSDOM("<body><div id=root></div></body>");
  copy.window.Element.prototype.scrollIntoView = () => {};
  const root = copy.window.document.getElementById("root");
  updateContent(root, markup);
  const answers = [];
  onAnswer(root, (key, value) => answers.push([key, value]));
  attachSelects(root, { check: "<svg></svg>", gap: 4, edge: 8 });
  attachSelects(root, { check: "<svg></svg>", gap: 4, edge: 8 });
  const copied = root.querySelector(".set-select");
  copied.click();
  const list = () => root.querySelector('[role="listbox"]');
  assert.ok(list(), "a press of the copied box opens no list");
  assert.deepEqual([...list().children].map((item) => item.getAttribute("aria-selected")), ["true", "false", "false"]);
  assert.equal(list().children[1].querySelector(".set-opt__hint").textContent, "경고 이상");
  updateContent(root, markup);
  assert.ok(list()?.isConnected, "an update closed the list that the copy opened");
  list().children[1].click();
  assert.deepEqual(answers, [["level", "warn"]], "the choice is not answered once as the value of its data-set");
  assert.equal(copied.value, "warn");
  copy.window.close();
});

test("the modal document gives the Select boxes of each content their behavior after it draws the content", async () => {
  const { readFile } = await import("node:fs/promises");
  const source = await readFile(new URL("../overlay.html", import.meta.url), "utf8");
  assert.match(source, /import \{ attachSelects \} from "\.\/components-form\.js";/);
  assert.match(source, /updateContent\(root, html\);\s*attachSelects\(root, \{ check: designIcon\("settings-check"\), gap: parseFloat\(CHROME\["set-pop-gap"\]\), edge: parseFloat\(CHROME\["set-pop-edge"\]\) \}\);/);
});
