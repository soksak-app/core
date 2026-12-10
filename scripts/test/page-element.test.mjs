// The element of a selector (F1987-27.104): the oracle of an apply reads the elements of the recorded page cases, and a case draws
// a part of the page only. So for each selector of a rule it also reads the element scripts/page-element.mjs builds: the subject of
// the selector under the elements of the compounds above it, in a document of jsdom that matches the selector. A selector whose
// element cannot be built gives null, and the apply leaves its rule.
import assert from "node:assert/strict";
import test from "node:test";
import { elementsOf, elementOf } from "../page-element.mjs";
import { unplacedRules } from "../component-coverage.mjs";
import { splitTop } from "../style-oracle.mjs";

const body = (selector) => {
  const built = elementOf(selector);
  return built === null ? null : built.document.body.innerHTML;
};

test("the element of a selector is its subject under the elements of the compounds above it", () => {
  assert.equal(body(".card[data-place] > .chrome:not(.sidebar-head)"), '<div class="card" data-place=""><div class="chrome"></div></div>');
  assert.equal(body(".project-column .bar-tab__x"), '<div class="project-column"><div class="bar-tab__x"></div></div>');
  // A type names the element; a state matches in the engaged state.
  const hovered = elementOf("button.bar-tab-add:focus-visible");
  assert.equal(hovered.document.body.innerHTML, '<button class="bar-tab-add"></button>');
  assert.equal(hovered.element.matches("button.bar-tab-add:focus-visible"), false);
});

test(":is() and :where() take their first alternative that is one compound, and :has() draws its element below", () => {
  assert.equal(body(":is(.chrome,.group__head)[data-tools=menu] > .chrome__more"), '<div class="chrome" data-tools="menu"><div class="chrome__more"></div></div>');
  assert.equal(body(":where(.a, .b.c) .d"), '<div class="a"><div class="d"></div></div>');
  assert.equal(body(".card:has(> .card-sidebar) > .chrome"), '<div class="card"><div class="card-sidebar"></div><div class="chrome"></div></div>');
  assert.equal(body(".set-row:has(.set-reset)"), '<div class="set-row"><div class="set-reset"></div></div>');
});

test("html and body are those of the document, with the attributes the selector names", () => {
  const seam = elementOf(":root[data-seam=line] .stage");
  assert.equal(seam.document.documentElement.getAttribute("data-seam"), "line");
  assert.equal(seam.document.body.innerHTML, '<div class="stage"></div>');
  const home = elementOf("body[data-screen=home] #home");
  assert.equal(home.document.body.getAttribute("data-screen"), "home");
  assert.equal(home.document.body.innerHTML, '<div id="home"></div>');
  assert.equal(body("html"), "");
});

test("a positional pseudo-class names the place of the subject among its siblings", () => {
  assert.equal(body(".x:nth-child(3)"), "<x-filler></x-filler><x-filler></x-filler><div class=\"x\"></div>");
  assert.equal(body(".x:nth-child(2n)"), '<x-filler></x-filler><div class="x"></div>');
  assert.equal(body(".x:nth-last-child(2)"), '<div class="x"></div><x-filler></x-filler>');
  assert.equal(body(".x:not(:first-child)"), '<x-filler></x-filler><div class="x"></div>');
  assert.equal(body(".set-box > .set-row:first-child"), '<div class="set-box"><div class="set-row"></div></div>');
});

test("siblings stand under a holder of no class", () => {
  assert.equal(body(".chrome__overlays:not([hidden]) + .chrome__acts"), '<x-filler><div class="chrome__overlays"></div><div class="chrome__acts"></div></x-filler>');
  assert.equal(body(".project-column + .work > .stage"), '<x-filler><div class="project-column"></div><div class="work"><div class="stage"></div></div></x-filler>');
});

test("a selector whose element the builder cannot draw gives null", () => {
  assert.equal(elementOf(".x:has(+ .y)"), null);
  assert.equal(elementOf(".x:lang(ko)"), null);
  // Only a control can be disabled.
  assert.equal(elementOf("div.x:disabled"), null);
  assert.deepEqual(elementsOf([".x:lang(ko)", "input.x:disabled"]).map(({ element }) => element?.localName ?? null), [null, "input"]);
});

test("every selector of the loose rules of the repository gives an element", () => {
  const selectors = [...new Set(unplacedRules().flatMap((rule) => splitTop(rule.head, ",")))];
  const unbuilt = elementsOf(selectors).filter(({ element }) => element === null).map(({ selector }) => selector);
  assert.deepEqual(unbuilt, []);
});

// A compound of no type whose class is a part of the spec takes the tag that the page draws for that part (F1987-45.42): a button
// part is a button, as cardButtonElement draws .ui-button, so a held rule .dbg-card__pick button.ui-button that the generator writes
// matches the element of the hand rule .dbg-card__pick .ui-button that it replaces.
test("a compound of no type takes the tag of the part of its class, and a type of the compound wins", () => {
  const tags = new Map([["ui-button", "button"], ["set__body", "div"]]);
  const of = (selector) => elementOf(selector, tags)?.document.body.innerHTML ?? null;
  assert.equal(of(".dbg-card__pick .ui-button"), '<div class="dbg-card__pick"><button class="ui-button"></button></div>');
  assert.ok(elementOf(".dbg-card__pick .ui-button", tags).element.matches(".dbg-card__pick button.ui-button"));
  assert.equal(of("span.ui-button"), '<span class="ui-button"></span>');
  assert.equal(of(".other"), '<div class="other"></div>');
  assert.deepEqual(elementsOf([".x .ui-button"], tags).map(({ element }) => element.localName), ["button"]);
});
