// The read of the screen of a background session (docs/spec/plugins.md#background-sessions): the full form of the screen message that
// the sidecar answers to screen.read (docs/spec/persistent-services.md#screen-message), as the rows of text of core.tab.read.
import { applyScreenMessage } from "@soksak/plugin-api/screen-hash";

/**
 * The visible rows of the screen message reply as text, top row first, and the zero-based cursor in them, {rows, cursor: {row, column}}:
 * the text of a row is the graphemes of its cells whose width is not 0, a cell whose grapheme is empty read as a space, without the
 * spaces at its end. A reply that applyScreenMessage refuses throws `core.tab.read: <reason>`.
 */
export function screenRead(reply) {
  let screen;
  try {
    ({ screen } = applyScreenMessage(null, reply));
  } catch (error) {
    throw new Error(`core.tab.read: ${error.message}`);
  }
  const rows = [];
  for (let row = 0; row < screen.rows; row += 1) {
    const cells = screen.cells.slice(row * screen.cols, (row + 1) * screen.cols);
    rows.push(cells.filter((cell) => cell.width !== 0).map((cell) => (cell.grapheme === "" ? " " : cell.grapheme)).join("").trimEnd());
  }
  return { rows, cursor: { row: screen.cursor.row, column: screen.cursor.col } };
}
