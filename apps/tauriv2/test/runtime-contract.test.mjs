// The Tauri runtime does not expose placement of individual regions and sends only the complete composition.
import assert from "node:assert/strict";
import test from "node:test";

// A document of a surface asks the host for the log policy at its load (action policy-read); the host interface below answers it with the
// default policy and does not record it.
const policyRead = { classes: { lifecycle: "error", input: "error", call: "error", io: "error", frame: "error" } };

test("Tauri page regions expose operations but only composition places geometry", async () => {
  // Records every call that goes through the Tauri invoke of the page environment.
  const recorded = [];
  const logged = [];
  const eventListeners = {};

  // The Tauri runtime interface that the page environment provides.
  globalThis.window = {
    __TAURI__: {
      core: {
        invoke(command, args) {
          if (command === "log" && args.request.action === "policy-read") return Promise.resolve(policyRead);
          // The batches of events are kept apart: the calls of the page under test are asserted one by one.
          if (command === "log" && args.request.action === "clock") return Promise.resolve({ ts_us: 1_791_000_000_000_456, mono_ns: 5_000_000_789 });
          // The statement of the clock anchor (workbench.log.clock) leads the first batch of a page and has its own test in the workbench.
          if (command === "log") logged.push([command, { ...args, request: { ...args.request, events: args.request.events.filter((event) => event.event !== "workbench.log.clock") } }]);
          else recorded.push([command, args]);
          return Promise.resolve(command === "wait_presented" ? { displayed: 42 }
            : command === "view_source_origins" ? { floor: 0, views: {} } : undefined);
        },
      },
      event: {
        listen(event, fn, _options) {
          // Registers an event listener.
          if (!eventListeners[event]) {
            eventListeners[event] = [];
          }
          eventListeners[event].push(fn);

          // Simulates event delivery: sends an image-event once to s1 and once to s2, twice in total.
          if (event === "image-event") {
            setTimeout(() => {
              const s1Event = {
                payload: {
                  surface: "s1",
                  name: "test-img",
                  event: { type: "test" },
                },
              };
              const s2Event = {
                payload: {
                  surface: "s2",
                  name: "test-img",
                  event: { type: "test" },
                },
              };
              eventListeners[event].forEach((listener) => {
                listener(s1Event);
                listener(s2Event);
              });
            }, 0);
          }
          return Promise.resolve(() => null);
        },
      },
      webview: {
        getCurrentWebview() {
          return { label: "surface" };
        },
      },
    },
  };

  // A location that has a surface id.
  globalThis.location = {
    search: "?id=s1",
  };

  // Imports the runtime module (an IIFE that captures global values).
  const { host, page } = await import("../runtime/index.js");

  // Clears the calls recorded before the test (the module import may have produced calls).
  recorded.length = 0;

  // A page of a surface reports a record of its own as an event of a batch of the host call log.
  await page.report({ level: "error", where: "sidecar @x/side", text: "send failed: gone" });
  const [command, { request }] = logged.at(-1);
  assert.equal(command, "log");
  assert.equal(request.action, "batch");
  assert.equal(request.events.length, 1);
  const [event] = request.events;
  assert.deepEqual({ level: event.level, event: event.event, fields: event.fields },
    { level: "error", event: "workbench.record.error", fields: { where: "sidecar @x/side", text: "send failed: gone" } });
  assert.ok(Number.isInteger(event.ts_us) && event.ts_us > 1.7e15, "the event carries the wall clock in microseconds");
  assert.ok(Number.isInteger(event.mono_ns) && event.mono_ns > 0, "the event carries the monotonic clock in nanoseconds");
  await assert.rejects(async () => page.report("send failed"), /report requires \{level, where, text\} strings/);
  await assert.rejects(host.call("report", { level: "info", where: "page", text: "ready" }), /unknown host call: report/);
  await page.document.attach("doc");
  assert.deepEqual(recorded.at(-1), ["document_attach", { request: { surface: "s1", document: "doc" } }]);
  await page.document.load("doc", "https://example.test");
  assert.deepEqual(recorded.at(-1), ["document_load", { request: { surface: "s1", document: "doc", url: "https://example.test" } }]);
  await host.call("documentPost", { surface: "s1", document: "doc", message: { ping: 1 } });
  assert.deepEqual(recorded.at(-1), ["document_post", { request: { surface: "s1", document: "doc", message: { ping: 1 } } }]);
  await host.call("cancelSurfaces", { ticket: 7 });
  assert.deepEqual(recorded.at(-1), ["cancel_surfaces", { request: { ticket: 7 } }]);
  await host.call("surfaceFocus", { surface: "s1" });
  assert.deepEqual(recorded.at(-1), ["surface_focus", { request: { surface: "s1" } }]);
  await host.call("surfaceFocus", { surface: "s1", decided: true });
  assert.deepEqual(recorded.at(-1), ["surface_focus", { request: { surface: "s1", decided: true } }]);
  // A view call runs a declared program of the project and cancels it (docs/spec/native-surfaces.md#program-runs).
  await host.call("programRun", { surface: "s1", id: 1, name: "lint", args: ["src"] });
  assert.deepEqual(recorded.at(-1), ["program_run", { request: { surface: "s1", id: 1, name: "lint", args: ["src"] } }]);
  await host.call("programCancel", { surface: "s1", id: 1 });
  assert.deepEqual(recorded.at(-1), ["program_cancel", { request: { surface: "s1", id: 1 } }]);
  await host.call("filesWatch", { surface: "s1", generation: 2, paths: ["/a"], recursive: false });
  assert.deepEqual(recorded.at(-1), ["files_watch", { request: { surface: "s1", generation: 2, paths: ["/a"], recursive: false } }]);
  await host.call("filesUnwatch", { surface: "s1", generation: 2, watch: 1 });
  assert.deepEqual(recorded.at(-1), ["files_unwatch", { request: { surface: "s1", generation: 2, watch: 1 } }]);
  // The keyboard of the window follows only surfaceFocus: no call holds the keys or ends a hold
  // (docs/spec/native-surfaces.md#keyboard-of-a-surface).
  await assert.rejects(host.call("keyboardHold"), /unknown host call: keyboardHold/);
  await assert.rejects(host.call("keyboardDecided"), /unknown host call: keyboardDecided/);
  assert.deepEqual(await host.call("waitPresented"), { displayed: 42 });
  assert.deepEqual(recorded.at(-1), ["wait_presented", {}]);
  assert.deepEqual(await host.call("viewSourceOrigins"), { floor: 0, views: {} });
  assert.deepEqual(recorded.at(-1), ["view_source_origins", {}]);
  // The sidecar routes of the main page (docs/spec/native-surfaces.md#view-surfaces).
  await host.call("sidecarListen", { sidecar: "x", id: "s1", on: true });
  assert.deepEqual(recorded.at(-1), ["sidecar_listen", { request: { sidecar: "x", id: "s1", on: true } }]);
  await host.call("viewSidecarRoute", { surface: "s1", generation: 2, sidecar: "x", id: "s1", on: false });
  assert.deepEqual(recorded.at(-1), ["view_sidecar_route", { request: { surface: "s1", generation: 2, sidecar: "x", id: "s1", on: false } }]);
  // An invalid argument is reported as a rejected promise, like the Wails runtime. Every call of the main page goes through settlingCalls.
  await host.call("viewSidecarSend", { source: "s1", generation: 2, sidecar: "x", surface: "s1", body: { value: 1 }, cids: ["b1.7"] });
  assert.deepEqual(recorded.at(-1), ["view_sidecar_send", { request: { source: "s1", generation: 2, sidecar: "x", surface: "s1", body: { value: 1 }, cids: ["b1.7"] } }]);
  await host.call("sidecarSend", { sidecar: "x", surface: "s1", body: { value: 1 }, cids: ["b1.7"] });
  assert.deepEqual(recorded.at(-1), ["sidecar_send", { sidecar: "x", surface: "s1", body: { value: 1 }, cids: ["b1.7"] }]);
  // A send that waits for its reply passes answer true (docs/spec/persistent-services.md#owned-session-messages).
  await host.call("sidecarSend", { sidecar: "x", surface: "s1", body: { value: 2 }, cids: ["b1.8"], answer: true });
  assert.deepEqual(recorded.at(-1), ["sidecar_send", { sidecar: "x", surface: "s1", body: { value: 2 }, cids: ["b1.8"], answer: true }]);
  await host.call("imageCaret", { surface: "s1", name: "img", x: 1, y: 2, width: 3, height: 4 });
  assert.deepEqual(recorded.at(-1), ["image_caret", { request: { surface: "s1", name: "img" }, x: 1, y: 2, w: 3, h: 4 }]);
  await host.call("imageText", { surface: "s1", name: "img", text: "accessible" });
  assert.deepEqual(recorded.at(-1), ["image_text", { request: { surface: "s1", name: "img" }, text: "accessible" }]);

  // Test: image.attach must invoke image_attach with { request: { surface, name, sidecar } }
  await page.image.attach("v", "@x/side");
  assert.deepEqual(
    recorded[recorded.length - 1],
    [
      "image_attach",
      { request: { surface: "s1", name: "v", sidecar: "@x/side" } },
    ],
    "image.attach: invokes image_attach with request object"
  );

  assert.equal(page.image.place, undefined);
  assert.equal(page.document.place, undefined);
  const regions = [{ name: "v", left: 1, top: 2, right: 3, bottom: 4, visible: true }];
  const overlays = [{ name: "toolbar", left: 5, top: 6, right: 7, bottom: 8, visible: true }];
  await page.composition.place(9, regions, overlays);
  assert.deepEqual(
    recorded[recorded.length - 1],
    [
      "composition_place",
      { request: { surface: "s1", revision: 9, regions, overlays } },
    ],
    "composition.place: invokes composition_place with a complete request"
  );

  // Test: image.focus must invoke image_focus with { request: { surface, name } }
  await page.image.focus("v");
  assert.deepEqual(
    recorded[recorded.length - 1],
    ["image_focus", { request: { surface: "s1", name: "v" } }],
    "image.focus: invokes image_focus with request object"
  );

  // Test: image.caret must invoke image_caret with the separate named arguments { request, x, y, w, h }
  await page.image.caret("v", 1, 2, 3, 4);
  assert.deepEqual(
    recorded[recorded.length - 1],
    [
      "image_caret",
      {
        request: { surface: "s1", name: "v" },
        x: 1,
        y: 2,
        w: 3,
        h: 4,
      },
    ],
    "image.caret: invokes image_caret with [request, x, y, w, h] as separate named args"
  );

  // Test: image.text must invoke image_text with the separate named arguments { request, text }
  await page.image.text("v", "hello");
  assert.deepEqual(
    recorded[recorded.length - 1],
    [
      "image_text",
      {
        request: { surface: "s1", name: "v" },
        text: "hello",
      },
    ],
    "image.text: invokes image_text with [request, text] as separate named args"
  );

  // Test: image.detach must invoke image_detach with { request: { surface, name } }
  await page.image.detach("v");
  assert.deepEqual(
    recorded[recorded.length - 1],
    ["image_detach", { request: { surface: "s1", name: "v" } }],
    "image.detach: invokes image_detach with request object"
  );

  // Test: image.on must filter events by surface
  let receivedEvents = [];
  await page.image.on((name, event) => {
    receivedEvents.push({ name, event });
  });

  // Waits until the events are handled.
  await new Promise((resolve) => setTimeout(resolve, 50));

  // It must receive only the events of s1, not of s2
  assert.equal(receivedEvents.length, 1, "image.on: receives exactly 1 event");
  assert.deepEqual(
    receivedEvents[0],
    { name: "test-img", event: { type: "test" } },
    "image.on: event is passed correctly"
  );
});
