#!/usr/bin/env node
// Writes the COFF object of the manifest of the Windows test executables of the Go host library: the resource RT_MANIFEST 1 of
// packages/host/rust/tests/platform/windows/test.manifest, which the Rust test executables embed through their linker, in the section
// .rsrc of an object that the Go linker links into each binary of a package that imports its package (`go/src/platform/windows/
// testmanifest`). Only the tests import that package, so no application takes the manifest of the tests.
//
// The object holds one section: three resource directories (type, name, language), one data entry and the manifest. The field
// OffsetToData of the data entry holds the offset of the manifest in the section, and a relocation IMAGE_REL_AMD64_ADDR32NB against
// the symbol of the section makes it the address of the manifest in the image.
//
// Run: node scripts/windows-test-manifest.mjs, and commit the object when the manifest changes; --check fails when the committed object
// is not the object of the manifest.

import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(import.meta.dirname, "..");
export const MANIFEST = resolve(root, "packages/host/rust/tests/platform/windows/test.manifest");
export const OBJECT = resolve(root, "packages/host/go/src/platform/windows/testmanifest/manifest_windows_amd64.syso");

const RT_MANIFEST = 24;
const MANIFEST_ID = 1;
const LANGUAGE = 0x0409;
const pad = (n) => (n + 7) & ~7;

/** The COFF object for AMD64 that holds manifest, the bytes of a manifest, as the resource RT_MANIFEST 1. */
export function manifestObject(manifest) {

  // The section: three directories of 16 bytes with one entry of 8 bytes each, a data entry of 16 bytes, then the manifest.
  const dataEntry = 3 * 24;
  const data = dataEntry + 16;
  const section = Buffer.alloc(pad(data + manifest.length));
  const directory = (at, id, offset) => {
    section.writeUInt16LE(1, at + 14); // NumberOfIdEntries
    section.writeUInt32LE(id, at + 16); // Name
    section.writeUInt32LE(offset >>> 0, at + 20); // OffsetToData
  };
  directory(0, RT_MANIFEST, (0x80000000 | 24) >>> 0);
  directory(24, MANIFEST_ID, (0x80000000 | 48) >>> 0);
  directory(48, LANGUAGE, dataEntry);
  section.writeUInt32LE(data, dataEntry); // OffsetToData, relocated to the address of the manifest
  section.writeUInt32LE(manifest.length, dataEntry + 4); // Size
  manifest.copy(section, data);

  const header = 20;
  const sectionHeader = 40;
  const raw = header + sectionHeader;
  const relocations = raw + section.length;
  const symbols = relocations + 10;

  const file = Buffer.alloc(symbols + 18 + 4);
  file.writeUInt16LE(0x8664, 0); // Machine: AMD64
  file.writeUInt16LE(1, 2); // NumberOfSections
  file.writeUInt32LE(symbols, 8); // PointerToSymbolTable
  file.writeUInt32LE(1, 12); // NumberOfSymbols
  file.write(".rsrc", header, "latin1"); // Name
  file.writeUInt32LE(section.length, header + 16); // SizeOfRawData
  file.writeUInt32LE(raw, header + 20); // PointerToRawData
  file.writeUInt32LE(relocations, header + 24); // PointerToRelocations
  file.writeUInt16LE(1, header + 32); // NumberOfRelocations
  file.writeUInt32LE(0x40000040, header + 36); // Characteristics: initialized data, readable
  section.copy(file, raw);
  file.writeUInt32LE(dataEntry, relocations); // VirtualAddress: the field OffsetToData of the data entry
  file.writeUInt32LE(0, relocations + 4); // SymbolTableIndex: the symbol of the section
  file.writeUInt16LE(3, relocations + 8); // Type: IMAGE_REL_AMD64_ADDR32NB
  file.write(".rsrc", symbols, "latin1"); // Name
  file.writeUInt16LE(1, symbols + 12); // SectionNumber
  file.writeUInt8(3, symbols + 16); // StorageClass: IMAGE_SYM_CLASS_STATIC
  file.writeUInt32LE(4, symbols + 18); // the size of the empty string table
  return file;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const object = manifestObject(readFileSync(MANIFEST));
  if (process.argv.includes("--check")) {
    if (!object.equals(readFileSync(OBJECT))) {
      console.error(`${OBJECT} is not the object of ${MANIFEST}; run node scripts/windows-test-manifest.mjs`);
      process.exit(1);
    }
  } else {
    writeFileSync(OBJECT, object);
  }
}
