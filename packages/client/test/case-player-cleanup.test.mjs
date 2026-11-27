import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { listCases } from "@soksak/client/testing";

// The child starts a case player, reports its configuration directory and the directory of its address, and exits without close.
const child = `
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { startCasePlayer } from "@soksak/client/testing";
const player = await startCasePlayer(process.argv[1]);
const endpoint = JSON.parse(readFileSync(join(player.configDir, "endpoint.json"), "utf8"));
process.stdout.write(JSON.stringify({ configDir: player.configDir, addressDirectory: endpoint.address.slice(0, endpoint.address.lastIndexOf("/")) }));
process.exit(0);
`;

test("a case player that is not closed removes its folders when its process exits", () => {
  const name = listCases()[0];
  const run = spawnSync(process.execPath, ["--input-type=module", "-e", child, name], { encoding: "utf8" });
  assert.equal(run.status, 0, run.stderr);
  const { configDir, addressDirectory } = JSON.parse(run.stdout);
  assert.equal(existsSync(configDir), false, `configuration directory ${configDir} remains`);
  assert.equal(existsSync(addressDirectory), false, `address directory ${addressDirectory} remains`);
});
