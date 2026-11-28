// The grant probe view (docs/spec/sidecars.md#folder-grant): it asks its fixture sidecar to list a path of the root of a request,
// which is the granted folder when the command names the grant and the project of the window otherwise, and it reports the answer
// as the status grantprobe.listing. An error of the sidecar or of a refused request is kept in the status and sent to the log.

/** The npm name of the fixture sidecar of the probe. */
export const SIDECAR = "@sok-check/sidecar-grantprobe";

/** The exposure port of the page: the bridge calls of the exposure, and the report of its errors to the application log. */
export function probeExposurePort(bridge) {
  return {
    register: bridge.exposure.register,
    reply: bridge.exposure.reply,
    changed: bridge.exposure.changed,
    report: (text) => bridge.runtime.error("grantprobe exposure", text),
    onRequest: (answer) => bridge.runtime.native.on("exposure-request", answer),
  };
}

/** Starts the probe. bridge is the view bridge, expose the exposure of the page and view the window of the view (its sokSurface). */
export async function startGrantProbe({ bridge, expose, view }) {
  const surface = view.sokSurface.surface;
  const sidecar = bridge.runtime.sidecar(SIDECAR);
  let current = null;
  const listeners = new Set();
  const set = (value) => {
    current = value;
    for (const listener of listeners) listener(current);
  };
  const fail = (text) => {
    set({ root: null, names: null, error: text });
    bridge.runtime.error("grantprobe", text);
  };
  await sidecar.on(surface, (body) => {
    if (typeof body?.error === "string") {
      fail(body.error);
    } else if (body?.event === "list") {
      set({ root: body.grant ? "granted" : "project", names: body.names, error: null });
    } else {
      fail(`the sidecar sent an unknown message ${JSON.stringify(body)}`);
    }
  });
  await sidecar.onFailure(surface, (reason) => fail(`the sidecar failed: ${reason}`));
  await bridge.commands.register("grantprobe.list", async ({ grant, path }) => {
    if (typeof grant !== "boolean") throw new TypeError(`grantprobe.list needs grant as a boolean, not ${JSON.stringify(grant)}`);
    if (typeof path !== "string") throw new TypeError(`grantprobe.list needs path as a string, not ${JSON.stringify(path)}`);
    await sidecar.send(surface, { operation: "list", path }, [], grant ? { grant: "folder" } : {});
    return null;
  });
  await bridge.commands.register("grantprobe.choose", async () => null);
  await expose.status("grantprobe.listing", () => current, (listener) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  });
}
