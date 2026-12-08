// The clipboard of Windows for pasteboard.mjs. Windows has one clipboard, which holds one item of formats, and no program that
// reads or writes every format, so koffi calls user32, kernel32 and gdi32: EnumClipboardFormats lists the formats, each in the order
// the clipboard gives, GetClipboardData gives the global memory of each, whose bytes are the data of the format, and a write puts each
// format back with SetClipboardData, so a restore gives the same bytes for every format that it read. A format is named by its
// constant of winuser.h, such as CF_UNICODETEXT, or by the name it was registered with. The metafile formats hold a handle of gdi32
// instead of memory: CF_ENHMETAFILE is the bits of the metafile and CF_METAFILEPICT the mapping mode and the extents, 4 bytes each,
// then the bits of the metafile. Windows synthesizes CF_BITMAP and CF_PALETTE from CF_DIB and CF_DIBV5, so they are left out when
// either is read and are synthesized again after the restore; otherwise they, the owner-display formats and the private and GDI
// object ranges hold handles whose data the clipboard does not give, and are listed as unreadable. The sequence number of the
// clipboard is the change count. pasteboard.mjs loads this module on Windows.
import koffi from "koffi";
import { PlatformOperationNotImplemented } from "../platform.mjs";

const user32 = koffi.load("user32.dll");
const kernel32 = koffi.load("kernel32.dll");
const gdi32 = koffi.load("gdi32.dll");
const GetLastError = kernel32.func("uint32_t __stdcall GetLastError()");
const OpenClipboard = user32.func("int __stdcall OpenClipboard(intptr_t owner)");
const CloseClipboard = user32.func("int __stdcall CloseClipboard()");
const EmptyClipboard = user32.func("int __stdcall EmptyClipboard()");
const EnumClipboardFormats = user32.func("uint32_t __stdcall EnumClipboardFormats(uint32_t format)");
const GetClipboardData = user32.func("intptr_t __stdcall GetClipboardData(uint32_t format)");
const SetClipboardData = user32.func("intptr_t __stdcall SetClipboardData(uint32_t format, intptr_t memory)");
const GetClipboardFormatNameW = user32.func("int __stdcall GetClipboardFormatNameW(uint32_t format, _Out_ uint8_t *name, int size)");
const RegisterClipboardFormatW = user32.func("uint32_t __stdcall RegisterClipboardFormatW(str16 name)");
const GetClipboardSequenceNumber = user32.func("uint32_t __stdcall GetClipboardSequenceNumber()");
const CreateWindowExW = user32.func("intptr_t __stdcall CreateWindowExW(uint32_t exStyle, str16 className, str16 name, uint32_t style, int x, int y, int width, int height, intptr_t parent, intptr_t menu, intptr_t instance, intptr_t parameter)");
const DestroyWindow = user32.func("int __stdcall DestroyWindow(intptr_t window)");
const GlobalAlloc = kernel32.func("intptr_t __stdcall GlobalAlloc(uint32_t flags, uintptr_t size)");
const GlobalLock = kernel32.func("void * __stdcall GlobalLock(intptr_t memory)");
const GlobalUnlock = kernel32.func("int __stdcall GlobalUnlock(intptr_t memory)");
const GlobalSize = kernel32.func("uintptr_t __stdcall GlobalSize(intptr_t memory)");
const GlobalFree = kernel32.func("intptr_t __stdcall GlobalFree(intptr_t memory)");
const GetEnhMetaFileBits = gdi32.func("uint32_t __stdcall GetEnhMetaFileBits(intptr_t metafile, uint32_t size, _Out_ uint8_t *data)");
const SetEnhMetaFileBits = gdi32.func("intptr_t __stdcall SetEnhMetaFileBits(uint32_t size, const uint8_t *data)");
const DeleteEnhMetaFile = gdi32.func("int __stdcall DeleteEnhMetaFile(intptr_t metafile)");
const GetMetaFileBitsEx = gdi32.func("uint32_t __stdcall GetMetaFileBitsEx(intptr_t metafile, uint32_t size, _Out_ uint8_t *data)");
const SetMetaFileBitsEx = gdi32.func("intptr_t __stdcall SetMetaFileBitsEx(uint32_t size, const uint8_t *data)");
const DeleteMetaFile = gdi32.func("int __stdcall DeleteMetaFile(intptr_t metafile)");

// winuser.h, winbase.h and winerror.h.
const STANDARD_FORMATS = new Map([
  [1, "CF_TEXT"], [2, "CF_BITMAP"], [3, "CF_METAFILEPICT"], [4, "CF_SYLK"], [5, "CF_DIF"], [6, "CF_TIFF"], [7, "CF_OEMTEXT"],
  [8, "CF_DIB"], [9, "CF_PALETTE"], [10, "CF_PENDATA"], [11, "CF_RIFF"], [12, "CF_WAVE"], [13, "CF_UNICODETEXT"],
  [14, "CF_ENHMETAFILE"], [15, "CF_HDROP"], [16, "CF_LOCALE"], [17, "CF_DIBV5"], [0x80, "CF_OWNERDISPLAY"], [0x81, "CF_DSPTEXT"],
  [0x82, "CF_DSPBITMAP"], [0x83, "CF_DSPMETAFILEPICT"], [0x8e, "CF_DSPENHMETAFILE"],
]);
const FORMAT_IDS = new Map([...STANDARD_FORMATS].map(([id, name]) => [name, id]));
const CF_BITMAP = 2;
const CF_METAFILEPICT = 3;
const CF_DIB = 8;
const CF_PALETTE = 9;
const CF_ENHMETAFILE = 14;
const CF_DIBV5 = 17;
// The formats whose data is a handle that the clipboard does not give as bytes.
const HANDLE_FORMATS = new Set([CF_BITMAP, CF_PALETTE, 0x80, 0x82, 0x83, 0x8e]);
const PRIVATE_FIRST = 0x200;
const GDI_OBJECT_LAST = 0x3ff;
const GMEM_MOVEABLE = 0x2;
const HWND_MESSAGE = -3;
const ERROR_ACCESS_DENIED = 5;
// METAFILEPICT of a 64-bit process: mm, xExt and yExt, then hMF at the offset 16.
const METAFILEPICT_SIZE = 24;
// Another process holds the clipboard open only while it reads or writes it, such as the clipboard history after each change, so an
// open that finds it held is tried again for at most this time.
const OPEN_WAIT_MS = 1000;

const sleep = (milliseconds) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);

/** The name of the format `id`: its constant, its registered name, or `#<id>`. */
export function formatName(id) {
  const standard = STANDARD_FORMATS.get(id);
  if (standard !== undefined) return standard;
  if (id >= PRIVATE_FIRST && id <= GDI_OBJECT_LAST) return `#${id}`;
  const buffer = Buffer.alloc(512);
  const length = GetClipboardFormatNameW(id, buffer, buffer.length / 2);
  return length > 0 ? buffer.subarray(0, length * 2).toString("utf16le") : `#${id}`;
}

/** The format of the name `name`: a constant, `#<id>`, or a registered name, which is registered when it is new. */
export function formatId(name) {
  const standard = FORMAT_IDS.get(name);
  if (standard !== undefined) return standard;
  const numbered = /^#([1-9][0-9]*)$/.exec(name);
  if (numbered !== null) return Number(numbered[1]);
  const id = RegisterClipboardFormatW(name);
  if (id === 0) throw new Error(`clipboard format ${name}: RegisterClipboardFormatW failed (error ${GetLastError()})`);
  return id;
}

/** Whether the format `id` holds a handle whose data the clipboard does not give. */
function handleFormat(id) {
  return HANDLE_FORMATS.has(id) || (id >= PRIVATE_FIRST && id <= GDI_OBJECT_LAST);
}

/** Whether Windows synthesizes the format `id` from another of the formats `ids`, so a restore of that format gives it again. */
function synthesized(id, ids) {
  return (id === CF_BITMAP || id === CF_PALETTE) && (ids.includes(CF_DIB) || ids.includes(CF_DIBV5));
}

/** Opens the clipboard for `owner`, 0 for a read, waiting while another process holds it open. */
function open(owner) {
  const end = Date.now() + OPEN_WAIT_MS;
  for (;;) {
    if (OpenClipboard(owner) !== 0) return;
    const error = GetLastError();
    if (error !== ERROR_ACCESS_DENIED || Date.now() >= end) throw new Error(`OpenClipboard failed (error ${error})`);
    // timer bound clipboard close: Windows sends no event when another process closes the clipboard, so the open is tried again
    // until OPEN_WAIT_MS ends.
    sleep(10);
  }
}

function close() {
  if (CloseClipboard() === 0) throw new Error(`CloseClipboard failed (error ${GetLastError()})`);
}

/** The bytes of the global memory `memory`. */
function memoryBytes(memory) {
  const size = GlobalSize(memory);
  if (size === 0) throw new Error(`GlobalSize failed (error ${GetLastError()})`);
  const base = GlobalLock(memory);
  if (base === null) throw new Error(`GlobalLock failed (error ${GetLastError()})`);
  try {
    return Buffer.from(new Uint8Array(koffi.view(base, size)));
  } finally {
    GlobalUnlock(memory);
  }
}

/** New moveable global memory that holds `bytes`, which the caller gives to the clipboard or frees. */
function globalBytes(bytes) {
  const memory = GlobalAlloc(GMEM_MOVEABLE, Math.max(bytes.length, 1));
  if (memory === 0) throw new Error(`GlobalAlloc failed (error ${GetLastError()})`);
  const base = GlobalLock(memory);
  if (base === null) {
    const error = GetLastError();
    GlobalFree(memory);
    throw new Error(`GlobalLock failed (error ${error})`);
  }
  new Uint8Array(koffi.view(base, bytes.length)).set(bytes);
  GlobalUnlock(memory);
  return memory;
}

/** The bits of the metafile `metafile` through `bitsOf(metafile, size, data)`. */
function metafileBits(metafile, bitsOf) {
  const size = bitsOf(metafile, 0, null);
  if (size === 0) throw new Error(`the metafile has no bits (error ${GetLastError()})`);
  const data = Buffer.alloc(size);
  if (bitsOf(metafile, size, data) !== size) throw new Error(`the bits of the metafile were not read (error ${GetLastError()})`);
  return data;
}

/** The bytes of the format `id` of the open clipboard, or null when the clipboard gives no data for it. */
function formatBytes(id) {
  const handle = GetClipboardData(id);
  if (handle === 0) return null;
  if (id === CF_ENHMETAFILE) return metafileBits(handle, GetEnhMetaFileBits);
  if (id !== CF_METAFILEPICT) return memoryBytes(handle);
  const picture = memoryBytes(handle);
  const metafile = Number(picture.readBigInt64LE(16));
  return Buffer.concat([picture.subarray(0, 12), metafileBits(metafile, GetMetaFileBitsEx)]);
}

/** Puts `bytes` as the format `id` on the open clipboard; the clipboard owns what it took. */
function putFormat(id, bytes) {
  if (id === CF_ENHMETAFILE) {
    const metafile = SetEnhMetaFileBits(bytes.length, bytes);
    if (metafile === 0) throw new Error(`SetEnhMetaFileBits failed (error ${GetLastError()})`);
    if (SetClipboardData(id, metafile) === 0) {
      const error = GetLastError();
      DeleteEnhMetaFile(metafile);
      throw new Error(`SetClipboardData of CF_ENHMETAFILE failed (error ${error})`);
    }
    return;
  }
  let metafile = 0;
  let data = bytes;
  if (id === CF_METAFILEPICT) {
    if (bytes.length <= 12) throw new Error("CF_METAFILEPICT holds no metafile");
    const bits = bytes.subarray(12);
    metafile = SetMetaFileBitsEx(bits.length, bits);
    if (metafile === 0) throw new Error(`SetMetaFileBitsEx failed (error ${GetLastError()})`);
    data = Buffer.alloc(METAFILEPICT_SIZE);
    bytes.copy(data, 0, 0, 12);
    data.writeBigInt64LE(BigInt(metafile), 16);
  }
  let memory = 0;
  try {
    memory = globalBytes(data);
    if (SetClipboardData(id, memory) === 0) throw new Error(`SetClipboardData of ${formatName(id)} failed (error ${GetLastError()})`);
  } catch (error) {
    if (memory !== 0) GlobalFree(memory);
    if (metafile !== 0) DeleteMetaFile(metafile);
    throw error;
  }
}

/** Refuses a named pasteboard, which Windows does not have. */
function general(name) {
  if (name !== null) throw new PlatformOperationNotImplemented("named pasteboard", "win32");
}

/** Every format of the clipboard: `{changeCount, items, unreadable}`, with one item when the clipboard holds a format. */
export function readBoard(name) {
  general(name);
  open(0);
  try {
    const changeCount = GetClipboardSequenceNumber();
    const ids = [];
    for (let id = EnumClipboardFormats(0); id !== 0; id = EnumClipboardFormats(id)) ids.push(id);
    if (ids.length === 0) return { changeCount, items: [], unreadable: [] };
    const entry = {};
    const missing = [];
    for (const id of ids) {
      if (synthesized(id, ids)) continue;
      const bytes = handleFormat(id) ? null : formatBytes(id);
      if (bytes === null) missing.push(formatName(id));
      else entry[formatName(id)] = bytes.toString("base64");
    }
    return { changeCount, items: [entry], unreadable: [missing] };
  } finally {
    close();
  }
}

/** Replaces the formats of the clipboard with the one item of items, or empties it, and returns its sequence number. */
export function writeBoard(items, name) {
  general(name);
  if (items.length > 1) throw new Error(`the clipboard of Windows holds one item, not ${items.length}`);
  // A clipboard that a process opens without a window is emptied for no owner, and Windows then refuses its SetClipboardData.
  const owner = CreateWindowExW(0, "STATIC", null, 0, 0, 0, 0, 0, HWND_MESSAGE, 0, 0, 0);
  if (owner === 0) throw new Error(`CreateWindowExW of the clipboard owner failed (error ${GetLastError()})`);
  try {
    open(owner);
    try {
      if (EmptyClipboard() === 0) throw new Error(`EmptyClipboard failed (error ${GetLastError()})`);
      for (const [format, value] of Object.entries(items[0] ?? {})) putFormat(formatId(format), Buffer.from(value, "base64"));
    } finally {
      close();
    }
    return GetClipboardSequenceNumber();
  } finally {
    DestroyWindow(owner);
  }
}

/** Windows has no named pasteboard to release. */
export function releaseBoard() {
  throw new PlatformOperationNotImplemented("named pasteboard", "win32");
}

/** The text of items, CF_UNICODETEXT up to its first NUL; null when no item holds it. */
export function boardText(items) {
  const text = items.find((item) => item.CF_UNICODETEXT !== undefined)?.CF_UNICODETEXT;
  if (text === undefined) return null;
  const decoded = Buffer.from(text, "base64").toString("utf16le");
  const end = decoded.indexOf("\0");
  return end === -1 ? decoded : decoded.slice(0, end);
}
