// The pasteboards of macOS for pasteboard.mjs: the JavaScript of osascript reads and writes every item of NSPasteboard by type, the
// general pasteboard of the person or a named pasteboard, and releases a named pasteboard. pasteboard.mjs loads this module on macOS.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { systemCommand } from "../platform.mjs";

// Runs a script with the JavaScript of osascript and returns the JSON result.
function jxa(body) {
  const script = `ObjC.import("AppKit");
function run(argv) { const input = JSON.parse(argv[0]); ${body} }`;
  return (input = {}) => {
    const output = execFileSync(...systemCommand("automationScript", [script, input]),
      { encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
    return output.trim() === "" ? null : JSON.parse(output);
  };
}

// The JavaScript that selects the pasteboard of input.name; a null name is the general pasteboard.
const selectBoard = "const board = input.name === null ? $.NSPasteboard.generalPasteboard : $.NSPasteboard.pasteboardWithName(input.name);";

const readItems = jxa(`
${selectBoard}
const items = [];
const unreadable = [];
const list = board.pasteboardItems;
for (let i = 0; i < list.count; i++) {
  const item = list.objectAtIndex(i);
  const entry = {};
  const missing = [];
  const types = item.types;
  for (let k = 0; k < types.count; k++) {
    const type = types.objectAtIndex(k).js;
    const data = item.dataForType(type);
    if (data.isNil()) missing.push(type);
    else entry[type] = data.base64EncodedStringWithOptions(0).js;
  }
  items.push(entry);
  unreadable.push(missing);
}
return JSON.stringify({ changeCount: board.changeCount, items, unreadable });`);

// An item can exceed the size limit of command arguments, so it is passed as a file.
const writeItems = jxa(`
const text = $.NSString.stringWithContentsOfFileEncodingError(input.file, $.NSUTF8StringEncoding, null).js;
input.items = JSON.parse(text);
${selectBoard}
board.clearContents;
const objects = $.NSMutableArray.array;
for (const entry of input.items) {
  const item = $.NSPasteboardItem.alloc.init;
  for (const [type, value] of Object.entries(entry)) {
    item.setDataForType($.NSData.alloc.initWithBase64EncodedStringOptions(value, 0), type);
  }
  objects.addObject(item);
}
if (input.items.length > 0 && !board.writeObjects(objects)) {
  throw new Error("pasteboard write failed for items with the types " + JSON.stringify(input.items.map((entry) => Object.keys(entry))));
}
return JSON.stringify(board.changeCount);`);

const releaseItems = jxa(`
${selectBoard}
board.releaseGlobally;
return "null";`);

/** Every item of the pasteboard `name` (the general pasteboard when null): `{changeCount, items, unreadable}`. */
export function readBoard(name) {
  return readItems({ name });
}

/** Replaces the items of the pasteboard `name` with items and returns its change count. */
export function writeBoard(items, name) {
  const directory = mkdtempSync(join(tmpdir(), "soksak-pasteboard-"));
  try {
    const file = join(directory, "items.json");
    writeFileSync(file, JSON.stringify(items));
    return writeItems({ file, name });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

/** Releases the named pasteboard `name` in the pasteboard server. */
export function releaseBoard(name) {
  releaseItems({ name });
}

/** The text of items, the UTF-8 of the type public.utf8-plain-text; null when no item holds it. */
export function boardText(items) {
  const text = items.find((item) => item["public.utf8-plain-text"] !== undefined)?.["public.utf8-plain-text"];
  return text === undefined ? null : Buffer.from(text, "base64").toString("utf8");
}
