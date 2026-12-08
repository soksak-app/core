// The shapes of the room components (the family room of docs/spec/components/room.json): the views of the clubhouse plugin draw them, and
// no workbench does. scripts/generate-components.mjs writes each component into a generated block of this file, and
// scripts/generate-view-ui.mjs copies the file into @soksak/plugin-api as ui-room.js, so a room view draws the shapes of the spec.
//
// This module imports nothing and draws in the document that it is given.
