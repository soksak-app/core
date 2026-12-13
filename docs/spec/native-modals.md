# Native modals

[한국어](native-modals.ko.md)

This specification defines `data-native-modal`. [Features](../features.md) records implementation, validation, and release status.

The mygo host creates no modal web view: a modal of its workbench is native UI ([native views](hosts.md#native-views)). This specification applies to the Wails and the Tauri host.

The application owns the existing debug view and picker DOM. `overlay.show()` renders a marked element in another native webview inside the main OS window. The element requires `dialog` or `menu`, a unique `id`, and an `aria-label`.

| Mode | Webview area | Background | Dismissal |
| --- | --- | --- | --- |
| `dialog` | Main content viewport | Black at 50% opacity; 3px blur on each background web document and image region | The debug view closes with its × button |
| dialog surface | Content of the window, sidebars included | Black at 50% opacity drawn by the page of the dialog; 3px blur on the drawing of the workbench and on each other document and image region | The page closes it ([dialogs](plugins.md#dialogs)) |
| `menu` | Picker rectangle extended by the size of its shadow on each side, limited to the window; the pointer is taken only on the picker | No backdrop or blur | Selection, outside click, or Escape |

The main document measures the card rectangle. Moving the card updates its DOM position without moving the full-viewport dialog webview. The dialog webview resizes with the main window, blocks background input, and remains above newly created surfaces; it opens only while no dialog surface is open. A [dialog surface](plugins.md#dialogs) is a view surface of a plugin, not a modal web view: its order is the rule of the [surface host container](native-surfaces.md#surface-host-container).

The dialog document draws the translucent backdrop with its `body::before` pseudo-element. The application background of the workbench is an element of the main document, and its native paint clip is the inline style of that element, so the dialog document, which receives only the style sheets of the main document, has neither; a copied application background would hide the native surfaces. The card is above the pseudo-element and remains clear. The main webview applies the CSS blur to its own content, and the host blurs each document web view, the page of a view surface and each document region, and each image region, with a native filter of the same radius ([native surfaces](native-surfaces.md)). A CSS filter in the dialog cannot blur a separate native webview. Behind every dialog, a dialog surface and a shown modal included, the drawing of the workbench is blurred with the radius `scrim-blur`: the main webview applies the CSS blur, which the host sets through `window.__soksakBackground`, the mygo workbench blurs its drawing itself, and on the gpuikit host, whose GPUI draws no filter over a drawing, the host blurs the view of the workbench with a native filter while a dialog is open ([gpuikit decisions](hosts.md#gpuikit-decisions)). Hosts assign the boolean `window.__soksakBackground` through webview APIs. The background script applies state assigned before its initialization and handles later assignments through the same property.

Opening, closing, surface creation, and surface navigation must apply the current background state. Closing removes the applied stylesheet without changing the page's existing styles. Reloading main removes its modal and background effect. Modal webviews and their initial documents are transparent; the card paints its own background. No additional OS window or platform visual-effect view is required.

Acceptance requires blur and translucent shading, clear dialog content, blocked background clicks and scrolling, ×-only debug view dismissal, and restored appearance and input after closing. `e2e/modal.test.mjs` judges them from the values that the host and the documents report: the `blurred` of each document and image region of a view surface in `host.window` and the CSS filter of the document of a module surface, the scrim background of the dialog document and no filter on it, the native hit of a point behind the dialog and the refusal of the elements behind it, and after the close no blur and the native hit of the document again (`settings blocks background input and closes only through its close button`, `an open modal's document receives the content the page updates`). Card movement, content updates, surface replacement and navigation, parent resizing, and main-document reload must preserve these requirements. Add and split menus apply neither background effect. The same window check also judges the blocked background clicks and scrolling by input events: a click and a wheel over a view behind open settings are delivered to the settings webview and not that view, which records no wheel (`core.surface.input`), and a wheel at that view after settings closes is delivered to it.

The visual definition is shared web code. Each platform still requires a working native webview host and behavior verification. The Wails host creates its additional web views through `nativeWebviewCreate` of the native library on macOS and on Linux; on Windows the Go host answers the creation with `native webview is not implemented on windows`. On Linux the library creates the view as a `WebKitWebView` that shares the web context and the settings of the main web view of its window, in the window composition above the main web view, with a user content manager of its own that runs the script of the host at the start of each document and accepts only string messages of documents of the origin of the main page; it registers the input of the view, ignores its page focus, places, rounds and raises it, and gives it the keyboard as a modal. `native_webview_test` of packages/native checks these behaviors on an X display. The acceptance of this specification is unverified on Linux, because `e2e/modal.test.mjs` has not run on the Wails application on Linux, and on Windows, because the Wails host creates no additional web view there.

The [private native API inventory](../operations/private-native-apis.md) records transparency and input dependencies and their necessity. Review it first if modal behavior fails after a native update.

## Toast overlay

The toasts lie at the bottom of the window above the status bar ([toasts](notifications.md#toasts)), and they are the topmost layer of a window. On the Wails and Tauri hosts the toast component is an element of the main page, and the container of the surface hosts lies above the main web view, so a surface would cover a toast. While no modal web view is open, the page sends the rectangle of each toast in the window overlays with `cut` true ([surface host container](native-surfaces.md#surface-host-container)). The host masks the container of the surface hosts with the bounds of the container minus each cut rectangle, so the main web view shows through at each toast and takes the pointer there, as in every window overlay. The page lays out the plane again when a toast opens or closes, so the cut rectangles follow the toast stack. While the notice center is open, the page sends the rectangle of its panel, the popover or the drawer, with `cut` true in the same way, so a surface does not cover the center.

- **Modals.** A dialog modal holds the toasts in its own document, and each change of the toasts while a dialog modal is shown sends an `overlayUpdate` of that modal, so its copy holds the toasts of the change. A menu modal decides the pointer of the window, so the page sends no cut rectangle while one is open. A dialog surface lies in the container of the surface hosts, so a cut shows the toast above the dialog, and the toast is not inert behind it ([exposure](exposure.md#methods)); an error of the workbench that appears while a dialog is open therefore shows above that dialog. A dialog page shows its own errors on its page ([view surfaces](native-surfaces.md#view-surfaces)).
- **Input.** The keyboard stays where it is: the main web view takes the pointer at a toast, and the close control of a toast runs `core.notices.close`.
- **Visibility period.** The page keeps the visibility period of each toast; a placement does not restart it.

The mygo host draws its toasts above its surfaces in native UI and sends no window overlay.

## Keyboard

A modal web view takes the keyboard of the window when its document reports that it rendered (`modalReady`), and not earlier, because a hidden web view that holds the keyboard would take keys that the person cannot see. A key that the person presses as the modal opens therefore waits for the modal instead of delivering keys to the view behind it: the show of a modal starts a key wait of the window before it removes the previous modal and creates the web view, and the keys that waited are delivered to the modal in their order once the ready request gave it the keyboard. Only keys wait; no pointer event is held, so a press on the scrim or on the modal is delivered to it. The wait also ends when the modal closes, when its show fails, when the process of its document ends, when a main page starts and when the window closes, which drops the keys; no time ends it. A show that replaces a modal keeps the wait for the replacement. The modal wait is the key wait of the window for the decision of the workbench ([keyboard of a surface](native-surfaces.md#keyboard-of-a-surface)): the keys wait while either waits. A core command that opens a modal answers after the host answered its show, so the wait is open when the command answers ([exposure](exposure.md#registration)).

## Usage

An empty value or any other value is rejected by `show()`. The element also
needs a unique, nonempty `id` and a nonempty `aria-label`. Choose the mode before
opening; to change modes, close and open the view again.
Only one overlay is open at a time, and `show()` refuses an element while a dialog surface is open with `the window shows the dialog <name> of <plugin>`. Opening another closes the previous native
view; its owner remains responsible for cleaning up the previous DOM.
The modal is open from `show()`, so `core.modal` and the keyboard of the
workbench follow it at once, and it stays open until `hide()` or until the host
refuses its `overlayShow`. A refusal ends the modal in the turn in which the
answer arrives, as `hide()` does, when that modal is still the one shown, and
then calls `refused(reason)`, the fourth argument of `show()`, so its owner
closes its layer: a question that waits for a pick of the modal ends without
one. A refusal of a modal that was replaced or closed before the answer changes
nothing, and the failure stays in the application log.

The following markup uses the example's `app.css` classes. The scrim remains in
the main document to block its DOM input; only the card is copied into the
native webview. In a native `dialog`, the copied card document draws the visual
scrim itself. The main document's background paint must not be copied into that
document.

```html
<div class="set-scrim" id="debug-scrim">
  <div id="debug" class="set-card" data-native-modal="dialog"
       role="dialog" aria-modal="true" aria-label="Debug">
    <header class="set-card__head">
      <span class="set-card__title">Debug</span>
      <button class="act" type="button" data-key="close" aria-label="Close">×</button>
    </header>
  </div>
</div>
```

In a native host, open that element after inserting it into the main document:

```js
import { overlay } from "./host.js";

const el = document.getElementById("debug");
const scrim = document.getElementById("debug-scrim");
const plane = document.getElementById("plane").getBoundingClientRect();
const r = el.getBoundingClientRect();
overlay.show(el, {
  x: r.left - plane.left, y: r.top - plane.top, w: r.width, h: r.height,
}, (key, value) => {
  if (key === "close") {
    overlay.hide(el);
    scrim.remove();
  }
  // Handle the card's other answers here.
});
el.style.visibility = "hidden";
```

Frames passed to `show()` and `place()` are CSS pixels relative to `#plane`.
The host numbers every content and position change of an open modal. The modal
document receives its first content as the answer to a call and later changes as
events, which arrive on different paths. It applies content and positions in
that numbered order and drops values older than the ones it applied
([`workbench/modal-order.js`](../../packages/workbench/modal-order.js)).
`show()` copies the root class, inner markup and page stylesheets, excluding
adopted stylesheets used for document-local effects. Content updates use the
same rule; background blur must never become a dialog style. It does not
hide or remove the original DOM. Keep that DOM measurable with
`visibility: hidden` if it owns layout, then call `overlay.place(el, rect)` when
it moves or changes size and `overlay.update(el)` when its content changes.
An update whose copy equals the copy that the host last received for the
shown modal sends nothing, so two callers of one change send one update.
The copy is read when the update is sent, so a change made while an update
waits is sent by that update.
JavaScript listeners and form properties are not serialized; use attributes
such as `checked`, `selected` and `value` for the copied initial state.

[`workbench/card.js`](../../packages/workbench/card.js) forwards `data-key` clicks and `data-set`
changes as `(key, value)`. Escape in a `menu` sends an empty key. A key on a
select box (`role="combobox"` with `data-key`) of the copy answers the key of the
box with the value `key:<key>`: ArrowDown and ArrowUp always, Enter, Space and
Escape while its list is open, because the box of the copy has no listener; the
owner hands that key to the box of its card. The owning
component decides what the answer does and removes its own DOM when closing;
outside-click handling belongs to that component too. The actual owners are
[`settings-ui.js`](../../packages/workbench/settings-ui.js) and [`plane.js`](../../packages/workbench/plane.js).
