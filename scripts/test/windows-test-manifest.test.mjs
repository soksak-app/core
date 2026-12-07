import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { MANIFEST, OBJECT, manifestObject } from "../windows-test-manifest.mjs";

test("the committed object of the Go Windows tests is the object of the manifest of the Rust tests", () => {
  assert.ok(manifestObject(readFileSync(MANIFEST)).equals(readFileSync(OBJECT)), "run node scripts/windows-test-manifest.mjs");
});

test("the object holds the manifest as the resource RT_MANIFEST 1 with a relocation of its address", () => {
  const manifest = Buffer.from("<assembly/>");
  const object = manifestObject(manifest);
  assert.equal(object.readUInt16LE(0), 0x8664, "machine AMD64");
  assert.equal(object.readUInt16LE(2), 1, "one section");
  assert.equal(object.toString("latin1", 20, 25), ".rsrc");
  const raw = object.readUInt32LE(20 + 20);
  const section = object.subarray(raw, raw + object.readUInt32LE(20 + 16));
  const entry = (directory) => [section.readUInt32LE(directory + 16), section.readUInt32LE(directory + 20)];
  const [type, names] = entry(0);
  assert.equal(type, 24, "RT_MANIFEST");
  const [name, languages] = entry(names & 0x7fffffff);
  assert.equal(name, 1);
  const [, data] = entry(languages & 0x7fffffff);
  const offset = section.readUInt32LE(data);
  assert.equal(section.readUInt32LE(data + 4), manifest.length, "the size of the manifest");
  assert.ok(section.subarray(offset, offset + manifest.length).equals(manifest), "the manifest at the offset of the data entry");
  const relocation = object.readUInt32LE(20 + 24);
  assert.equal(object.readUInt16LE(20 + 32), 1, "one relocation");
  assert.equal(object.readUInt32LE(relocation), data, "the relocation of the field OffsetToData");
  assert.equal(object.readUInt16LE(relocation + 8), 3, "IMAGE_REL_AMD64_ADDR32NB");
});
