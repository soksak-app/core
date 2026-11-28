// Connects a settings store of a test through the page-wire cases of the connection (docs/spec/cases/page-wire/settings-connect.json and
// settings-connect-again.json). Each case holds the appearance reply that the page reads at the connection. The page writes the log policy
// once per process (packages/workbench/log-policy.js keeps the policy it wrote), so the first connection of a process plays the case with
// the policy call and each later one plays the case without it. The case is selected until the test ends.
import { pageWireOpen, selectPageWire } from "@soksak/runtime";

let connections = 0;

/**
 * Connects the store with connectSettings while the case answers the calls of the page at the connection. A test whose page-wire case is
 * open plays the connection on that case, which must hold the calls of the connection. Otherwise the helper selects the settings-connect case
 * until the test ends, so that one test plays one case.
 */
export async function connectSettingsWithAppearance(t, connectSettings, store) {
  if (!pageWireOpen()) {
    const wire = selectPageWire(connections === 0 ? "settings-connect" : "settings-connect-again");
    connections += 1;
    t.after(async () => await wire.finish());
  }
  await connectSettings(store);
  // The connection is the start of this test, so its steps are split from the own steps of the case (docs/spec/cases/page-wire/README.md).
  wire.markStart();
}
