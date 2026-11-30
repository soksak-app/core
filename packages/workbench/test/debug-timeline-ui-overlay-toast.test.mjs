// A toast that arrives while the debug view is shown reaches the copy of the view that the host shows in its dialog: the copy is
// the last overlay update that the page sent after the toast (docs/spec/native-modals.md#toast-overlay).
import assert from "node:assert/strict";
import test from "node:test";
import { open, startPage } from "./support/debug-timeline.mjs";

test("an error toast that arrives while the debug view is shown is in the last overlay copy that the page sends", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-rejected-file", {
    replies: {
      logQuery: [
        startPage({ rejected: ["logs/files-old.jsonl: schema 2 is not 3"] }),
        { error: 'log query level "loud" is not one of error, warn, info, debug, trace' },
      ],
    },
  });
  try {
    await ui.showDebugTimeline();
    await assert.rejects(ui.filterDebugTimeline({ level: "loud" }));
    const copies = wire.calls.filter((call) => call.name === "overlayUpdate").map((call) => call.payload.html);
    assert.match(copies.at(-1), /filter: log query level &quot;loud&quot;|filter: log query level "loud"/, "the last copy of the view lacks the error toast that arrived after its previous copy");
  } finally {
    await close();
  }
  await wire.finish();
});
