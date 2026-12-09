// Redraws the plane and the chrome when a setting changes. The page start connects it before the core commands exist: a window check or
// the settings file can change a setting at any time after them, and a change without this listener would not be drawn.
import { drawnFrameText } from "./frame-text.js";
import { currentGrid, setGap } from "./plane.js";
import { halfGap, onSettingsChange, value } from "./settings.js";

/**
 * Connects the redraw of a setting change and returns its disconnect. drawFrame draws the first row with the prepared layout and the plane
 * (drawFrame of page-layout.js); redraw draws the rest of the chrome that reads the settings.
 */
export function connectSettingsRedraw({ drawFrame, redraw }) {
  return onSettingsChange(() => {
    setGap(halfGap());
    // A window without a plane redraws the first row only when the frame scale changes. The plane is redrawn on every setting change.
    if (currentGrid() || drawnFrameText() !== value("textSize")) drawFrame();
    redraw();
  });
}
