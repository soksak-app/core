// The client of connectThroughSok sends every message through one `sok session` process (docs/spec/cli.md#session) and behaves as
// the client of connect: the checks below play the endpoint cases of the client tests through the built sok.
import { test } from "node:test";
import assert from "node:assert/strict";
import { rmSync } from "node:fs";
import { join } from "node:path";
import { connectThroughSok, EndpointError } from "../client.js";
import { startCasePlayer } from "@soksak/client/testing";
import { builtSok } from "@soksak/client/testing/sok-build";

async function play(t, name, options) {
  const server = await startCasePlayer(name, options);
  t.after(() => server.close());
  return server;
}

async function connected(t, server) {
  const client = await connectThroughSok({ configDir: server.configDir, sok: builtSok() });
  t.after(async () => {
    client.close();
    await client.stopped;
  });
  return client;
}

const screenIs = (screen) => (value) => value.screen === screen;

test("requests through sok are matched to their replies by id when answered out of order", async (t) => {
  const server = await play(t, "replies-out-of-order");
  const client = await connected(t, server);
  const [screen, windows] = await Promise.all([
    client.request("status.get", { window: "main", name: "core.screen" }),
    client.request("windows.list"),
  ]);
  assert.equal(screen.screen, "workspace");
  assert.equal(windows[0].window, "main");
  assert.deepEqual(server.requests.map((m) => m.id), [1, 2]);
});

test("notifications through sok are delivered to listeners", async (t) => {
  const server = await play(t, "notifications-until-unsubscribe");
  const client = await connected(t, server);
  const names = [];
  const off = client.on("status.changed", (params) => {
    names.push(params.name);
    off();
  });
  await client.request("status.watch", { window: "main", name: "core.screen" });
  await client.request("windows.list");
  assert.deepEqual(names, ["core.screen"]);
});

test("an error reply through sok is an EndpointError with the code", async (t) => {
  const server = await play(t, "error-window-missing");
  const client = await connected(t, server);
  await assert.rejects(client.request("status.get", { window: "gone", name: "core.screen" }), (error) => {
    assert.ok(error instanceof EndpointError);
    assert.equal(error.code, 1003);
    assert.match(error.message, /gone/);
    return true;
  });
});

test("a watch through sok resolves from a status.changed notification and unwatches", async (t) => {
  const server = await play(t, "watch-from-status-changed");
  const client = await connected(t, server);
  const unwatched = new Promise((resolve) => server.events.on("request", (m) => m.method === "status.unwatch" && resolve()));
  assert.equal((await client.watch("main", "core.screen", screenIs("workspace"))).screen, "workspace");
  await unwatched;
  assert.deepEqual(server.requests.map((m) => m.method), ["status.watch", "status.get", "status.unwatch"]);
});

test("close through sok ends the session, rejects pending requests and stops the process", async (t) => {
  const server = await play(t, "closed-by-client-pending");
  const client = await connectThroughSok({ configDir: server.configDir, sok: builtSok() });
  const received = server.nextRequest("windows.list");
  const pending = client.request("windows.list");
  await received;
  client.close();
  await assert.rejects(pending, /connection closed/);
  assert.match((await client.ended).message, /connection closed/);
  await client.stopped;
});

test("a connection that the host closes ends the client through sok with the error of sok", async (t) => {
  const server = await play(t, "closed-by-host-pending");
  const client = await connected(t, server);
  const got = server.nextRequest("status.get");
  const pending = client.request("windows.list");
  const watching = client.watch("main", "core.screen", () => false);
  await got;
  await assert.rejects(pending, { message: "endpoint connection closed" });
  await assert.rejects(watching, { message: "endpoint connection closed" });
  await assert.rejects(client.request("windows.list"), /connection closed/);
  await client.stopped;
});

test("a missing endpoint.json fails before sok starts", async (t) => {
  const server = await play(t, "no-request");
  const file = join(server.configDir, "endpoint.json");
  rmSync(file);
  await assert.rejects(connectThroughSok({ configDir: server.configDir, sok: builtSok() }), (error) => error.message.includes(file));
  assert.equal(server.connections.size, 0);
});

test("a sok that cannot start is an error naming it", async (t) => {
  const server = await play(t, "no-request");
  const sok = join(server.configDir, "no-sok");
  await assert.rejects(connectThroughSok({ configDir: server.configDir, sok }), (error) => error.message.includes(sok));
});
