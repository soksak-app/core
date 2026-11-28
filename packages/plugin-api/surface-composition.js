// Manages the declared native regions and the DOM overlays as one composition snapshot.

import { attachRegion, regionInsets } from "./document-region.js";
import { attachImage } from "./image-region.js";

function sameNames(actual, expected, what) {
  const left = [...actual].sort();
  const right = [...expected].sort();
  if (left.length !== right.length || left.some((name, index) => name !== right[index])) {
    // default: when the declaration is an empty list, the error sentence writes the expected names as none.
    throw new Error(`${what} must exactly match the surface declaration (expected ${right.join(", ") || "none"})`);
  }
}

function inThisDocument(element, name, view) {
  if (!(element instanceof view.Element) || element.ownerDocument !== view.document) {
    throw new Error(`surface composition ${name} must be an element in this document`);
  }
}

function restoreDataset(root, previous) {
  if (previous === undefined) delete root.dataset.surfaceComposition;
  else root.dataset.surfaceComposition = previous;
}

/**
 * Creates the surface composition from the validated declaration and the runtime port. Only page.js calls this internal function.
 * It is a separate module so that the full snapshot and the failure cleanup can be verified without a browser.
 */
export async function createSurfaceCompositionController(
  runtimePage,
  declaration,
  { regions = {}, overlays = {}, input = {} } = {},
  view = window,
  viewport = null,
) {
  if (!declaration) throw new Error("this page has no surface composition declaration");
  // The regions and overlays of a view are declared in its composition; the composition of a view runs in the view document.
  // default: regions and overlays are optional in a view; a view without them declares none (docs/spec/plugins.md#view-surfaces).
  const declaredRegions = declaration.regions ?? [];
  // default: overlays are optional in a view, as regions are (docs/spec/plugins.md#view-surfaces).
  const declaredOverlays = declaration.overlays ?? [];
  sameNames(Object.keys(regions), declaredRegions.map((region) => region.name), "composition regions");
  sameNames(Object.keys(overlays), declaredOverlays, "composition overlays");
  for (const [name, element] of Object.entries({ ...regions, ...overlays })) {
    inThisDocument(element, name, view);
  }
  // The input handler of each image region is given with the creation and exists from its attachment, so no input event waits for
  // a handler (docs/spec/native-surfaces.md#image-regions). A creation without input gives no handler, which holds only for a
  // declaration without an image region.
  // default: a creation without input gives no handler, as the signature writes.
  const images = declaredRegions.filter((region) => region.kind !== "document").map((region) => region.name).sort();
  const given = input !== null && typeof input === "object" ? Object.keys(input).sort() : null;
  if (!given || given.length !== images.length || given.some((name, index) => name !== images[index] || typeof input[name] !== "function")) {
    // default: a declaration without image regions writes the expected names as none.
    throw new Error(`composition input must exactly match the image regions of the surface declaration (expected ${images.join(", ") || "none"})`);
  }

  const viewportOf = () => typeof viewport === "function" ? viewport() : viewport;
  // default: for a page that did not pass viewport, the whole document is the composition root.
  const compositionRoot = viewportOf() ?? view.document.documentElement;
  const root = compositionRoot;
  const previousComposition = root.dataset.surfaceComposition;
  root.dataset.surfaceComposition = declaration.kind;
  const internal = new Map();
  let active = true;
  let observer = null;
  let changed = null;
  let resizeFrame = null;
  // The animation frame that starts the observation. Cleanup before the start cancels it.
  let observeFrame = null;
  let pending = Promise.resolve();
  const inactiveError = () => Object.assign(
    new Error("surface composition is inactive"),
    { code: "SURFACE_COMPOSITION_INACTIVE" },
  );
  const reportFailure = (error) => {
    // default: the thrown value may not be an Error, so without message the value itself is written.
    const message = `surface composition failed: ${error?.message ?? error}`;
    runtimePage.surfaces.report(message);
    console.error(message);
  };

  let cleanupPromise = null;
  // Detaches every region once and reports each failure; it returns the failures and never throws, so the creation
  // path and dispose share one cleanup and each failure is reported once.
  // default: a repeated call must wait for the same cleanup operation.
  const cleanup = () => cleanupPromise ??= (async () => {
    active = false;
    observer?.disconnect();
    if (changed) {
      view.removeEventListener("resize", changed);
      view.removeEventListener("scroll", changed, true);
    }
    if (resizeFrame !== null) view.cancelAnimationFrame(resizeFrame);
    if (observeFrame !== null) view.cancelAnimationFrame(observeFrame);
    await pending;
    const results = await Promise.allSettled([...internal.values()].map(({ handle }) => handle.detach()));
    restoreDataset(root, previousComposition);
    const failures = results.filter((result) => result.status === "rejected");
    // default: the thrown value may not be an Error, so without message the value itself is written.
    for (const failure of failures) runtimePage.surfaces.report(`surface composition cleanup failed: ${failure.reason?.message ?? failure.reason}`);
    return failures;
  })();
  const detachAll = async () => {
    const failures = await cleanup();
    if (failures.length) throw new AggregateError(failures.map(({ reason }) => reason), "surface composition cleanup failed");
  };

  try {
    for (const declared of declaredRegions) {
      const element = regions[declared.name];
      const handle = declared.kind === "document"
        ? attachRegion(runtimePage.document, element, declared.name, view, { observe: false, report: runtimePage.surfaces.report })
        : attachImage(runtimePage.image, element, declared.name, declared.sidecar, { report: runtimePage.surfaces.report, input: input[declared.name] });
      internal.set(declared.name, { declared, element, handle });
    }

    const attached = await Promise.allSettled([...internal.values()].map(({ handle }) => handle._ready));
    const failed = attached.find((result) => result.status === "rejected");
    if (failed) throw failed.reason;

    let revision = 0;
    const measured = (name, element) => {
      const { insets: viewportInsets, visible } = regionInsets(element, view);
      const currentViewport = viewportOf();
      const insets = currentViewport
        ? (() => {
            const region = element.getBoundingClientRect();
            const rootRect = currentViewport.getBoundingClientRect();
            return {
            left: region.left - rootRect.left,
            top: region.top - rootRect.top,
            right: rootRect.right - region.right,
            bottom: rootRect.bottom - region.bottom,
          };
        })()
        : viewportInsets;
      return { name, ...insets, visible };
    };
    const snapshot = () => {
      const regionSnapshot = [...internal.values()]
        .map(({ declared, element }) => measured(declared.name, element));
      const overlaySnapshot = declaredOverlays
        .map((name) => measured(name, overlays[name]));
      return { regionSnapshot, overlaySnapshot };
    };
    // The geometry of the last placement. One view resize reaches both the ResizeObserver and the resize listener, so an
    // observed placement equal to the last one is not sent. composition.update always sends its placement.
    let lastGeometry = null;
    let lastPlacement = null;
    const place = (explicit = false) => {
      const { regionSnapshot, overlaySnapshot } = snapshot();
      const geometry = JSON.stringify([regionSnapshot, overlaySnapshot]);
      if (!explicit && active && geometry === lastGeometry) return lastPlacement;
      lastGeometry = geometry;
      const current = ++revision;
      const work = pending.catch((error) => {
        if (error?.code !== "SURFACE_COMPOSITION_INACTIVE") reportFailure(error);
      }).then(() => {
        if (!active) throw inactiveError();
        return runtimePage.composition.place(current, regionSnapshot, overlaySnapshot);
      });
      lastPlacement = work;
      work.catch(() => {
        // A refused placement did not reach the host, so the next one sends its geometry again.
        if (lastPlacement === work) lastGeometry = null;
      });
      pending = work.catch((error) => {
        if (error?.code !== "SURFACE_COMPOSITION_INACTIVE") reportFailure(error);
      });
      return work;
    };

    // Observers catch geometry changes; there is no polling.
    // ResizeObserver catches size changes of the region, all its ancestors and the viewport, and the scroll and resize listeners catch
    // the window size and the scroll. MutationObserver catches a position move of the same size caused by a style change
    // (for example, ResizeObserver does not fire when a grid changes left or top).
    const submit = () => { place().catch(reportFailure); };
    observer = new view.ResizeObserver(submit);
    // The observation starts at the next animation frame. That runs before the observation round of that frame, so the first observations are all
    // delivered in one round. An observation that starts during the observation round (in the microtask of another callback) defers the first observation of a depth that has already passed
    // to the next frame, and WebKit reports a ResizeObserver loop error (F32). The size in between is sent by the first place() below, and later changes are
    // received by the first observation.
    observeFrame = view.requestAnimationFrame(() => {
      observeFrame = null;
      if (!active) return;
      const observed = new Set();
      for (const element of [...Object.values(regions), ...Object.values(overlays)]) {
        for (let node = element; node; node = node.parentElement) {
          if (!observed.has(node)) {
            observed.add(node);
            observer.observe(node);
          }
        }
      }
      const initialViewport = viewportOf();
      if (initialViewport && !observed.has(initialViewport)) {
        observed.add(initialViewport);
        observer.observe(initialViewport);
      }
    });
    changed = () => {
      if (resizeFrame !== null) return;
      resizeFrame = view.requestAnimationFrame(() => {
        resizeFrame = null;
        submit();
      });
    };
    view.addEventListener("resize", changed);
    view.addEventListener("scroll", changed, true);
    await place();

    const region = (name) => {
      const entry = internal.get(name);
      if (!entry) throw new Error(`surface composition has no region ${JSON.stringify(name)}`);
      const handle = entry.handle;
      if (entry.declared.kind === "document") {
        const exposed = {
          name, onState: handle.onState, load: handle.load, zoom: handle.zoom, go: handle.go,
          post: handle.post, onMessage: handle.onMessage.bind(handle), subscribe: handle.subscribe.bind(handle),
          entry: handle.entry.bind(handle), back: handle.back.bind(handle), forward: handle.forward.bind(handle),
          reload: handle.reload.bind(handle), stop: handle.stop.bind(handle), boxes: handle.boxes.bind(handle),
          capture: handle.capture.bind(handle),
        };
        Object.defineProperty(exposed, "state", { get: () => handle.state });
        // The same history as the document handle of a page (docs/spec/native-surfaces.md#document-regions).
        Object.defineProperty(exposed, "history", { get: () => handle.history });
        return Object.freeze(exposed);
      }
      return Object.freeze({
        name, on: handle.on, focus: handle.focus, setCaret: handle.setCaret,
        setAccessibleText: handle.setAccessibleText,
      });
    };

    return Object.freeze({
      kind: declaration.kind,
      region,
      update(change) {
        if (typeof change !== "function") return Promise.reject(new Error("composition.update requires a function"));
        try {
          change();
        } catch (error) {
          return Promise.reject(error);
        }
        return place(true);
      },
      dispose: detachAll,
    });
  } catch (error) {
    await cleanup();
    throw error;
  }
}
