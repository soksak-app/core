// Reads the size and the pixels of an 8-bit RGB or RGBA PNG file, which the still captures of a document region are
// (docs/spec/native-surfaces.md#region-capture). Other PNG formats are refused with an explicit error, so a check never reads
// a picture it cannot judge as its pixels.
import { readFileSync } from "node:fs";
import { inflateSync } from "node:zlib";

const SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const CHANNELS = { 2: 3, 6: 4 };

/** Reads the chunks of the PNG file at path, and returns {width, height, channels, pixels} with pixels as one RGBA buffer per pixel row. */
export function readPixels(path) {
  const file = readFileSync(path);
  if (!file.subarray(0, 8).equals(SIGNATURE)) throw new Error(`${path} is not a PNG file`);
  let offset = 8;
  let header = null;
  const data = [];
  while (offset < file.length) {
    const length = file.readUInt32BE(offset);
    const type = file.subarray(offset + 4, offset + 8).toString("latin1");
    const body = file.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      header = { width: body.readUInt32BE(0), height: body.readUInt32BE(4), bitDepth: body[8], colorType: body[9], interlace: body[12] };
    } else if (type === "IDAT") {
      data.push(body);
    } else if (type === "IEND") {
      break;
    }
    offset += 12 + length;
  }
  if (!header) throw new Error(`${path} has no IHDR chunk`);
  const channels = CHANNELS[header.colorType];
  if (header.bitDepth !== 8 || !channels || header.interlace !== 0) {
    throw new Error(`${path} is ${header.bitDepth}-bit color type ${header.colorType} interlace ${header.interlace}; only 8-bit RGB or RGBA is read`);
  }
  const stride = header.width * channels;
  const raw = inflateSync(Buffer.concat(data));
  if (raw.length !== (stride + 1) * header.height) throw new Error(`${path} has ${raw.length} bytes of scanlines, expected ${(stride + 1) * header.height}`);
  const rows = [];
  let previous = Buffer.alloc(stride);
  for (let y = 0; y < header.height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let x = 0; x < stride; x++) {
      const left = x >= channels ? line[x - channels] : 0;
      const up = previous[x];
      const upLeft = x >= channels ? previous[x - channels] : 0;
      let predictor;
      if (filter === 0) predictor = 0;
      else if (filter === 1) predictor = left;
      else if (filter === 2) predictor = up;
      else if (filter === 3) predictor = (left + up) >> 1;
      else if (filter === 4) {
        const p = left + up - upLeft;
        const pa = Math.abs(p - left), pb = Math.abs(p - up), pc = Math.abs(p - upLeft);
        predictor = pa <= pb && pa <= pc ? left : pb <= pc ? up : upLeft;
      } else throw new Error(`${path} row ${y} has the unknown filter ${filter}`);
      line[x] = (line[x] + predictor) & 0xff;
    }
    rows.push(line);
    previous = line;
  }
  return { width: header.width, height: header.height, channels, rows };
}

/** The RGB value of the pixel at column x and row y of a picture read by readPixels. */
export function pixelAt(picture, x, y) {
  if (!Number.isInteger(x) || !Number.isInteger(y) || x < 0 || y < 0 || x >= picture.width || y >= picture.height) {
    throw new RangeError(`pixel ${x},${y} is outside ${picture.width}x${picture.height}`);
  }
  const at = x * picture.channels;
  const row = picture.rows[y];
  return [row[at], row[at + 1], row[at + 2]];
}
