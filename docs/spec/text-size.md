# Text size

[한국어](text-size.ko.md)

The example application changes the text size of one card or of the whole window. It does not zoom the main webview: the layout and native surfaces are placed in unzoomed CSS pixels, so a webview zoom moves them out of the window. Implementation and validation status are recorded in [features](../features.md).

## Scope

The scope is the place the user pressed last:

- A press on a card, including its native terminal region or browser document, selects that card.
- A press on the frame outside the plane (the project bar, the space bar, the frame chrome, or the stage around the plane) selects the frame. A press inside the plane that no card takes, such as on a gap between cards, leaves the scope as it is.
- A key input is not a press: it leaves the scope as it is, also when it goes to the native region of a card.

A press on a card stops being the scope when that card leaves the layout or the window stops showing its space, and the focused card is the scope again. A press on the frame stays the scope.

The window starts with the focused card as the scope. A window without a focused card, such as the project home before a space opens, has the frame as the scope, because the frame is the only place whose text it shows.

## Steps and values

A text size is a factor. The steps are 0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, and 3, the text size steps of `packages/workbench/workbench.json` ([settings tab](settings.md#values)). Enlarging moves to the next larger step, reducing to the next smaller step, and restoring sets 1. Enlarging at 3 and reducing at 0.5 leave the value unchanged.

- The frame factor applies to the frame chrome and to every card.
- A card factor applies to that card only.
- A card's effective factor is the frame factor multiplied by the card factor.

The frame factor is the common setting `textSize`. A card factor is stored in the card's layout data as `textSize` and is saved with the space; a card without it has factor 1.

## Rendering

- The frame chrome (project bar and space bar) uses CSS `zoom` with the frame factor, so its rows grow with the text and the plane receives the remaining height. The project bar zooms in each of its places: in the first row, in the row under the work area and in the column at a side of the work area, whose width grows with its text as mygo and gpuikit draw it, so the plane receives the remaining width.
- The first row is `round(max(38px, 36px × frame factor))` high, where 38px and 36px are the chrome metrics `chrome-h` and `chrome-row-h` ([layout values](settings.md#layout-values)), and the window title bar takes the same height in the presented frame that draws the row, so the window buttons stay centred in the row ([window buttons](hosts.md#window-buttons)). A change of the frame factor is drawn by a prepared layout ([title bar height](native-surfaces.md#title-bar-height)).
- A DOM card's content uses CSS `zoom` with the card's effective factor inside its slot; the slot rectangle, and therefore native placement, does not change.
- No layout or placement reads a rectangle of an element inside these zoom subtrees: the first row height comes from the factor, and native placement reads the slot. WebKit before 7624 reports the rectangle of such an element divided by its zoom and WebKit 7624 and later report it with the zoom applied, so a reading inside the subtrees would differ between the supported macOS versions.
- A view of a section that a drawn sidebar holds reads the frame factor, because a section is in no card. A section that the sidebar left keeps the last scale of its view.
- A view of the open dialog surface, a shown [modal](plugins.md#presentations) included, reads the frame factor, because a dialog covers the window and is in no card.
- The picker, the menu layer that the title bar, a card head or a sidebar opens, reads the frame factor, because it is chrome and in no card: each of its lengths and texts is its step of the scale times the frame factor, as the case `docs/spec/cases/picker-lengths.json` gives them. The page multiplies each by `--frame-text`, which the layer carries on its own element, and does not zoom the layer, because the placement reads the rectangle of the layer and a [menu modal](native-modals.md) draws a copy of that element.
- The settings tab and the project home read no text size factor, because they are in no card and are no frame chrome: the frame factor zooms the chip of the settings tab in the first row and no text of the tab. Each text of the two is its chrome metric, which is the same length at every size setting ([the scale](host-parity.md#the-scale)), or a text at the base size (a metric `-at-base`), which is the size setting times the metric over `text-base`, as the case `docs/spec/cases/settings-text-size.json` gives them; a step of the scale follows the size setting alone. The page zooms neither of them, and mygo and gpuikit scale neither of their texts by the size setting or by a text size factor.
- A view of the tab of a [layer](plugins.md#layers) without a home, and of a [tab overlay](plugins.md#tab-overlays) of that tab, reads the frame factor, because a layer without a home is in no card; this holds in the shown space and in a space off the screen, so the view never reads an error or `null`. The tab of a layer with a home is a tab of its home card and reads the effective factor of that card.
- A view first mounted as a retained tab outside the current plane starts with the current frame factor multiplied by its stored owning-card factor. A view already mounted outside the plane keeps its last scale; when it enters the current plane, the live card scale takes over.
- A terminal card sets its font size to 13 points multiplied by the effective factor. The sidecar recomputes the cell size, columns, and rows from that size.
- A browser document region sets its page zoom to the effective factor. The host keeps the factor when it places the region or the surface scale changes.

## Commands and shortcuts

| Command | Effect |
| --- | --- |
| `core.text.larger` | Enlarge the text of the current scope |
| `core.text.smaller` | Reduce the text of the current scope |
| `core.text.reset` | Restore the text of the current scope to factor 1 |

The status `core.text` reports `{scope: {kind: "frame"} or {kind: "card", card}, frame, cards}`, where `cards` maps each card identifier to its card factor.

The View menu of both hosts has the items 글자 크게 (Command `=`), 글자 작게 (Command `-`), and 글자 기본 크기 (Command `0`). A menu key equivalent works whatever view has the keyboard focus, including a native terminal region or a browser document, and each item runs the command in the main page of the application's main window, or of its frontmost visible window when the application has not been active and has no main window.
