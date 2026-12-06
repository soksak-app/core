// The read of the screen of a background session (docs/spec/plugins.md#background-sessions): the full form of the screen message that
// the sidecar answers to screen.read (docs/spec/persistent-services.md#screen-message), as the rows of text of core.tab.read.
import { applyScreenMessage } from "@soksak/plugin-api/screen-hash";

/**
 * The visible rows of the screen message reply as text, top row first, the cells of each of those rows and the zero-based cursor in
 * them, {rows, cells, cursor: {row, column}}: the text of a row is the graphemes of its cells whose width is not 0, a cell whose grapheme
 * is empty read as a space, without the spaces at its end, and a row of cells ends at its last cell that is not a blank of the default
 * colors without attribute. A reply that applyScreenMessage refuses throws `core.tab.read: <reason>`.
 */
export function screenRead(reply) {
  let screen;
  try {
    ({ screen } = applyScreenMessage(null, reply));
  } catch (error) {
    throw new Error(`core.tab.read: ${error.message}`);
  }
  const rows = [];
  const cells = [];
  for (let row = 0; row < screen.rows; row += 1) {
    const start = row * screen.cols;
    const line = screen.cells.slice(start, start + screen.cols);
    rows.push(line.filter((cell) => cell.width !== 0).map((cell) => (cell.grapheme === "" ? " " : cell.grapheme)).join("").trimEnd());
    // applyScreenMessage leaves out the link of a cell, so the link is read from the cell of the reply at the same index.
    const read = line.map((cell, column) => readCell(cell, reply.cells[start + column].link));
    while (read.length > 0 && isDefaultBlank(read.at(-1), line[read.length - 1])) read.pop();
    cells.push(read);
  }
  return { rows, cells, cursor: { row: screen.cursor.row, column: screen.cursor.col } };
}

// The flags of the attributes of a cell of the screen message that a cell of the read gives as booleans.
const FLAGS = [["bold", 0x01], ["italic", 0x04], ["underline", 0x08], ["inverse", 0x20], ["dim", 0x02]];

/**
 * A cell of the screen message as a cell of the rows of terminal.screen.rows: {ch, width, bold, italic, underline, inverse, dim, link},
 * where ch is absent for a blank cell and link is absent without a link. The colors of the screen message are resolved for the theme,
 * so the read gives none.
 */
function readCell(cell, link) {
  const read = cell.grapheme === "" ? { width: cell.width } : { ch: cell.grapheme, width: cell.width };
  for (const [name, flag] of FLAGS) read[name] = (cell.attributes & flag) !== 0;
  if (typeof link === "string") read.link = link;
  return read;
}

/** Whether a cell is a blank of the default colors without attribute and link, which ends no row of cells. */
function isDefaultBlank(read, cell) {
  return read.ch === undefined && read.width === 1 && read.link === undefined && cell.attributes === 0 && cell.fg === null && cell.bg === null;
}
