// The start of the page stores. index.html and the workbench tests call this one function, so a test starts the settings and the
// project list in the order and with the host calls of the page (docs/spec/native-host.md#page-start).
import { pluginUnits } from "./environment.js";
import { connectSettings } from "./settings.js";
import { startSourceOriginIngress } from "./source-origins.js";

/**
 * Connects the settings and the project list of the window to the store. The one store read of the start is shared by the settings and the
 * registry. Resolves with the promise of the project initialisation once the tab state is ready; the caller awaits that promise.
 * projects is the project list module of the window (projects.js).
 */
export async function startPageStores(storage, projects, { afterTabState = () => {} } = {}) {
  // The one store read of the start: the settings and the registry apply it (docs/spec/native-host.md#page-start).
  const startRead = storage.snapshot();
  await connectSettings(storage, startRead);
  // The source generations of the native view sources are seeded before the layout is placed.
  await startSourceOriginIngress();
  // default: a plugin that is not loaded declares no surface.unload.
  const initialising = projects.initialise(storage, (plugin) => pluginUnits().find((unit) => unit.id === plugin)?.unload ?? false, startRead);
  // Tab state is available before initialise activates the requested project and waits for its first presentation.
  await Promise.race([
    projects.tabStatesOpened().then((result) => {
      if (!result.opened) throw result.error;
    }),
    initialising.then(() => { throw new Error("project initialization ended before tab state became ready"); }),
  ]);
  afterTabState();
  return initialising;
}
