// An item dependsOn is the key of a Toggle of the same page, which disables the item while it is off; any other dependsOn is refused
// with the page, the section and the item (docs/spec/settings.md#declarations).
import assert from "node:assert/strict";
import test from "node:test";
import { validateManifest } from "../index.js";

const toggle = { component: "Toggle", key: "saver", label: "Saver", default: true };
const delay = (dependsOn) => ({ component: "Number", key: "delay", label: "Delay", default: 5, min: 1, max: 60, dependsOn });
const manifest = (...items) => ({
  id: "probe", maker: "soksak", name: "Probe", description: "검사용 표면.", mark: "p", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
  settings: [{ id: "probe", label: "Probe", description: "Probe settings.", sections: [{ id: "main", label: "Main", items }] }],
});
const refusal = "plugin probe: plugin.json settings: page probe, section main, item 1: dependsOn must name the key of a Toggle of the page";

test("an item whose dependsOn is the key of a Toggle of the same page passes", () => {
  assert.doesNotThrow(() => validateManifest(manifest(toggle, delay("saver"))));
});

test("a dependsOn that is not a text, or names no Toggle key of the page, is refused with the page, the section and the item", () => {
  for (const dependsOn of [{ key: "saver", value: true }, "missing", "delay"]) {
    assert.throws(() => validateManifest(manifest(toggle, delay(dependsOn))), { message: refusal }, JSON.stringify(dependsOn));
  }
});
