// Checks the chrome of the main window of each host against the design (settings-36 11.html, row F1217-18-16 of docs/features.md): the title
// bar row is the declared chrome height, 38 points (.tb); a card header is the declared head height, 28 points (.card-h); a project tab
// of the top bar is the design tab height, 22 points (.ptab). Each size is the rect of its declared element in the started window.
// The colours and the fonts of the design are not declared statuses, so this check does not read them.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";

// The design heights, in points, of the declared metrics of packages/workbench/workbench.json.
const TITLE_BAR_HEIGHT = 38;
const CARD_HEADER_HEIGHT = 28;
const PROJECT_TAB_HEIGHT = 22;

for (const app of Object.values(APPS)) {
  test(`${app.name}: the chrome of the main window has the design heights`, { timeout: 300000 }, async (t) => {
    console.info(`START ${app.name}: chrome design heights`);
    const s = await open(t, app);
    await fresh(s);
    await s.presented();
    const bar = await s.rect("core.chrome.bar");
    assert.equal(bar.height, TITLE_BAR_HEIGHT, `${app.name}: the title bar row is ${bar.height} points high, want ${TITLE_BAR_HEIGHT}`);
    const header = await s.rect("core.card.header", 0);
    assert.equal(header.height, CARD_HEADER_HEIGHT, `${app.name}: the card header is ${header.height} points high, want ${CARD_HEADER_HEIGHT}`);
    const projects = await s.get("core.projects");
    assert.ok(projects.length > 0, `${app.name}: core.projects lists no project, so no project tab is measured`);
    const tab = await s.rect("core.project-tab", 0);
    assert.equal(tab.height, PROJECT_TAB_HEIGHT, `${app.name}: the project tab is ${tab.height} points high, want ${PROJECT_TAB_HEIGHT}`);
  });
}
