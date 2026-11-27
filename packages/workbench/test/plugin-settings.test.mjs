import test from "node:test";
import assert from "node:assert/strict";
import { setPluginSettings, value } from "../settings.js";

test("string plugin settings accept a bounded value and reject an empty or long one", () => {
  const manifest = { id: "probe", settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [{ component: "Text", label: "Font", key: "font.family", kind: "text", default: "D2Coding", maxLength: 12 }] }] }] };
  assert.throws(() => setPluginSettings([manifest], { probe: { "font.family": "" } }), /string value/);
  assert.throws(() => setPluginSettings([{ ...manifest, id: "long" }], { long: { "font.family": "a much too long name" } }), /string value/);
  setPluginSettings([{ ...manifest, id: "valid" }], { valid: { "font.family": "Menlo" } });
  assert.equal(value("valid.font.family"), "Menlo");
});

test("address plugin settings accept an empty or http address and reject another value", () => {
  const manifest = { id: "web", settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [{ component: "Text", label: "홈 주소", key: "home", kind: "address", default: "" }] }] }] };
  assert.throws(() => setPluginSettings([manifest], { web: { home: "file:///etc" } }), /address value/);
  assert.throws(() => setPluginSettings([{ ...manifest, id: "web2" }], { web2: { home: `https://a.test/${"x".repeat(2048)}` } }), /address value/);
  setPluginSettings([{ ...manifest, id: "web3" }], { web3: { home: "https://example.test/" } });
  assert.equal(value("web3.home"), "https://example.test/");
  setPluginSettings([{ ...manifest, id: "web4" }], {});
  assert.equal(value("web4.home"), "");
});

// docs/spec/plugins.md: a string declaration has a maxLength, so a declaration without one is refused at the declaration.
test("a string plugin setting without a maxLength is refused at its declaration", () => {
  const manifest = { id: "nomax", settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [{ component: "Text", label: "Font", key: "font.family", kind: "text", default: "D2Coding" }] }] }] };
  assert.throws(() => setPluginSettings([manifest]), { message: "plugin nomax.font.family: string default and maxLength are invalid" });
});

// docs/spec/settings.md#controls: an Order stores the four sides, each once.
test("an order plugin setting accepts the four sides once each and rejects another list", () => {
  const manifest = { id: "ord", settings: [{ id: "main", label: "설정", sections: [{ id: "main", label: "설정", items: [
    { component: "Order", key: "side.order", label: "순서", default: ["left", "right", "top", "bottom"] }] }] }] };
  assert.throws(() => setPluginSettings([manifest], { ord: { "side.order": ["left", "left", "top", "bottom"] } }), /order value must hold the four sides, each once/);
  setPluginSettings([{ ...manifest, id: "ord2" }], { ord2: { "side.order": ["top", "left", "right", "bottom"] } });
  assert.deepEqual(value("ord2.side.order"), ["top", "left", "right", "bottom"]);
});
