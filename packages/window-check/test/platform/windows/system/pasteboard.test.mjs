// The clipboard of Windows through pasteboard.mjs on the live system (platform/windows/pasteboard.mjs). Windows has one clipboard,
// the clipboard of the person, and no named pasteboard for a test, so this file saves the clipboard before its tests and restores it
// after them with the operations that it tests, and fails when the restore does not give the saved clipboard back.
import assert from "node:assert/strict";
import test from "node:test";
import koffi from "koffi";
import {
  pasteboardDifference, pasteboardText, readPasteboard, releasePasteboard, restorableItems, restoreFailure, writePasteboard,
} from "../../../../pasteboard.mjs";

const base64 = (bytes) => Buffer.from(bytes).toString("base64");

const saved = readPasteboard();
test.after(() => {
  const { items } = restorableItems(saved);
  const written = writePasteboard(items);
  assert.equal(restoreFailure(items, written, readPasteboard()), null, "the clipboard of the person was restored");
});

/** A DIB of 2 by 2 pixels of 32 bits: BITMAPINFOHEADER, then the pixels. */
function dib() {
  const header = Buffer.alloc(40);
  header.writeUInt32LE(40, 0);
  header.writeInt32LE(2, 4);
  header.writeInt32LE(2, 8);
  header.writeUInt16LE(1, 12);
  header.writeUInt16LE(32, 14);
  header.writeUInt32LE(16, 20);
  return Buffer.concat([header, Buffer.from([0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0])]);
}

/** The bits of an enhanced metafile that draws a rectangle. */
function enhancedMetafile() {
  const gdi32 = koffi.load("gdi32.dll");
  const CreateEnhMetaFileW = gdi32.func("intptr_t __stdcall CreateEnhMetaFileW(intptr_t reference, str16 file, void *bounds, str16 description)");
  const Rectangle = gdi32.func("int __stdcall Rectangle(intptr_t context, int left, int top, int right, int bottom)");
  const CloseEnhMetaFile = gdi32.func("intptr_t __stdcall CloseEnhMetaFile(intptr_t context)");
  const GetEnhMetaFileBits = gdi32.func("uint32_t __stdcall GetEnhMetaFileBits(intptr_t metafile, uint32_t size, _Out_ uint8_t *data)");
  const DeleteEnhMetaFile = gdi32.func("int __stdcall DeleteEnhMetaFile(intptr_t metafile)");
  const context = CreateEnhMetaFileW(0, null, null, null);
  assert.notEqual(context, 0, "CreateEnhMetaFileW");
  Rectangle(context, 0, 0, 10, 10);
  const metafile = CloseEnhMetaFile(context);
  assert.notEqual(metafile, 0, "CloseEnhMetaFile");
  try {
    const data = Buffer.alloc(GetEnhMetaFileBits(metafile, 0, null));
    assert.equal(GetEnhMetaFileBits(metafile, data.length, data), data.length);
    return data;
  } finally {
    DeleteEnhMetaFile(metafile);
  }
}

test("a write puts every format with its bytes, and a restore of that reading gives the same bytes and its sequence number", () => {
  const custom = base64([0, 1, 2, 255, 0, 0]);
  const text = base64(Buffer.from("copied ✓\0", "utf16le"));
  const written = writePasteboard([{ CF_UNICODETEXT: text, "soksak.window-check.probe": custom, CF_DIB: base64(dib()) }]);
  const first = readPasteboard();
  assert.equal(first.changeCount, written);
  assert.equal(first.items.length, 1);
  assert.deepEqual(first.unreadable, [[]]);
  const [item] = first.items;
  assert.equal(item.CF_UNICODETEXT, text);
  assert.equal(item["soksak.window-check.probe"], custom);
  assert.equal(item.CF_DIB, base64(dib()));
  // Windows synthesizes CF_DIBV5, CF_BITMAP and CF_PALETTE from CF_DIB: the bitmap and the palette are handles that a restore of the
  // DIB gives again, so the reading leaves them out.
  assert.ok(item.CF_DIBV5 !== undefined && item.CF_BITMAP === undefined && item.CF_PALETTE === undefined, Object.keys(item).join(", "));
  assert.equal(pasteboardText(), "copied ✓");
  const again = writePasteboard(first.items);
  assert.equal(restoreFailure(first.items, again, readPasteboard()), null);
});

test("a metafile is saved as its bits and restored with the same bits", () => {
  const bits = base64(enhancedMetafile());
  writePasteboard([{ CF_ENHMETAFILE: bits }]);
  const first = readPasteboard();
  const [item] = first.items;
  assert.equal(item.CF_ENHMETAFILE, bits);
  // CF_METAFILEPICT, which Windows synthesizes from the enhanced metafile, is its mapping mode, its extents and its bits.
  assert.ok(Buffer.from(item.CF_METAFILEPICT, "base64").length > 12, Object.keys(item).join(", "));
  const again = writePasteboard(first.items);
  assert.equal(pasteboardDifference(first.items, readPasteboard().items), null);
  assert.equal(readPasteboard().changeCount, again);
});

test("an empty write empties the clipboard, which reads no item", () => {
  const written = writePasteboard([]);
  assert.deepEqual(readPasteboard(), { changeCount: written, items: [], unreadable: [] });
  assert.equal(pasteboardText(), null);
});

test("Windows has one clipboard: a named pasteboard and more than one item are refused", () => {
  assert.throws(() => readPasteboard("app.soksak.window-check.test"), /^PlatformOperationNotImplemented: named pasteboard is not implemented on win32$/);
  assert.throws(() => releasePasteboard("app.soksak.window-check.test"), /^PlatformOperationNotImplemented: named pasteboard is not implemented on win32$/);
  assert.throws(() => writePasteboard([{ CF_UNICODETEXT: base64([0, 0]) }, {}]), /^Error: the clipboard of Windows holds one item, not 2$/);
});
