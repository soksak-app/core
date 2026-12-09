// The shapes of the room components (the family room of docs/spec/components/room.json): the views of the clubhouse plugin draw them, and
// no workbench does. scripts/generate-components.mjs writes each component into a generated block of this file, and
// scripts/generate-view-ui.mjs copies the file into @soksak/plugin-api as ui-room.js, so a room view draws the shapes of the spec.
//
// This module imports nothing and draws in the document that it is given.

// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** Creates the state dot of a member row: work while the room waits for its answer, wait while its program asks, idle while its session is open, none without an open session in the document doc, in the tone of state. */
export function roomStateDotElement(doc, { state = null } = {}) {
  const el = doc.createElement("span");
  el.className = "room-dot";
  if (state !== null) el.dataset.state = state;
  return el;
}
// generated:end roomStateDot
