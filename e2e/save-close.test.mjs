// The native core close boundary consumes a declared fixture's save reply and modified report.
// The file save of a plugin is checked by that plugin; this fixture writes no file.
// The fixture plugin probeclose is preinstalled in every check configuration.
import assert from "node:assert/strict";
import test from "node:test";
import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";

const tabOf = (grid, id) => grid.cards.flatMap((card) => card.tabs ?? []).find((tab) => tab.tab === id);

for (const app of Object.values(APPS)) {
  test(`${app.name}: save replies that retain modified state keep the native tab open`, { timeout: 120000 }, async (t) => {
    const s = await open(t, app);
    s.expectNotices([{ kind: "error", match: /probeclose\.save left the tab modified$/, reason: "the save of the probe leaves the tab modified" }]);
    await fresh(s);
    const card = (await s.get("core.grid")).cards.find((entry) => entry.pane !== null);
    const { tab } = await s.run("core.card.add-tab", { card: card.id, plugin: "probeclose" });
    s.cleanup(async () => {
      if (!tabOf(await s.get("core.grid"), tab)) return;
      const reply = await s.run("core.tab.close", { tab });
      if (reply.closed) return;
      const picker = await s.until("core.picker", (value) => value.open, "close probe cleanup did not ask");
      await s.run("core.picker.pick", { index: picker.items.findIndex((item) => item.name === "저장하지 않고 닫기") });
    });
    await s.registered(tab, ["command probeclose.prepare", "command probeclose.save", "status probeclose.state"]);
    const saveAndClose = async () => {
      assert.deepEqual(await s.run("core.tab.close", { tab }), { closed: false });
      const picker = await s.until("core.picker", (value) => value.open, "a modified close did not ask");
      const index = picker.items.findIndex((item) => item.name === "저장하고 닫기");
      assert.ok(index >= 0, "the close question omitted the declared save action");
      await s.run("core.picker.pick", { index });
    };
    await s.run("probeclose.prepare", { keepModified: true }, tab);
    await s.until("core.grid", (grid) => tabOf(grid, tab)?.modified === true, "the fixture's modified report did not reach core");
    const refusal = "저장하지 못했습니다 · probeclose.save left the tab modified";
    s.expectError(/tab error .*: 저장하지 못했습니다 · probeclose\.save left the tab modified$/, "the save of the probe leaves the tab modified");
    await saveAndClose();
    // The picker closes before its asynchronous action. This error is emitted only after core consumes the save reply.
    const refused = await s.until("core.grid", (grid) => tabOf(grid, tab)?.error === refusal,
      "core did not report the completed save's remaining modified state");
    assert.equal(tabOf(refused, tab).modified, true, "a successful save reply discarded the remaining modified tab");
    assert.deepEqual(await s.get("probeclose.state", tab), { saves: 1, modified: true });
    await s.run("probeclose.prepare", { keepModified: false }, tab);
    await saveAndClose();
    await s.until("core.grid", (grid) => !tabOf(grid, tab), "the same tab did not close after its next save cleared modified state");
    t.diagnostic("The native core consumes save completion and modified reports separately; this fixture establishes no file write-race result.");
  });
}
