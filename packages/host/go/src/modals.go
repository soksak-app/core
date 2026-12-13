// Display, layout, update, hiding, content delivery, ready notification, and pick delivery of native modals.
//
// The page sends the content of a [data-native-modal] element when it opens it. A modal is rendered by another web view added to the
// same window.

package host

import (
	"context"
	"encoding/json"
	"fmt"
	"math"
	"net/url"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// OverlayRequest holds the values needed to render a [data-native-modal] element in another view.
type OverlayRequest struct {
	Mode      string  `json:"mode"`
	Card      Rect    `json:"card"`
	ID        string  `json:"id"`
	Title     string  `json:"title"`
	Rect      Rect    `json:"rect"`
	ClassName string  `json:"className"`
	HTML      string  `json:"html"`
	CSS       string  `json:"css"`
	Border    string  `json:"border"`
	Radius    float64 `json:"radius"`
}

// OverlayContent is the content that a modal view requests after it loads.
type OverlayContent struct {
	Mode      string `json:"mode"`
	Card      Rect   `json:"card"`
	Title     string `json:"title"`
	CSS       string `json:"css"`
	ClassName string `json:"className"`
	HTML      string `json:"html"`
	Border    string `json:"border"`
}

// UpdateRequest is the new content of an open modal. It holds only the values that the page measured from the element. An already open
// modal keeps its position and size.
type UpdateRequest struct {
	ID string `json:"id"`
	OverlayContent
}

// modal is the content that the child modal web view currently draws.
//
// The page shows only one [data-native-modal] element at a time and closes it before showing the next element,
// so one record also holds which modal it is.
type modal struct {
	instance uint64
	// The id of the element. The modal page puts this value in every call, and a call with another id is the last one
	// that a closed modal sent.
	id      string
	content OverlayContent
	// revision rises whenever the content or the position changes. The modal page discards a value older than this.
	revision uint64
	// Tells whether the page finished rendering and started to show the web view. The same display is not done twice.
	shown bool
	// Tells whether the web view was shown and the keyboard focus was handed over. host.window reports this value.
	visible bool
	// painted tells whether the revealed web view presented its first frame on the screen. host.window.presented waits for it,
	// so the time it reports is a time at which the modal is on the screen (docs/spec/exposure.md, host.window.presented).
	painted bool
	// ended tells whether the WebContent process of the document of the modal ended. That document presents no frame, so the
	// first-frame wait of host.window.presented ends with a failure.
	ended  bool
	radius float64
	// view is the child WebView of this instance. It is created hidden and
	// is closed when this instance is replaced or closed.
	view *nativeWebview
}

// heldDialog tells whether surface is a dialog surface (docs/spec/plugins.md#dialogs): a view whose start value dialog, which the sync of
// the surfaces carries and the host holds, is not null. The id is opaque, so its form decides nothing (docs/spec/exposure.md#surface-ids).
// The host derives the dialog of the window from the placement of that surface. Call it on the UI thread, as the record is.
func (s *Surfaces) heldDialog(surface string) bool {
	spec := s.viewRecords().specs[surface]
	return spec != nil && spec.start.IsDialog()
}

// OverlayPick publishes the key and value that the modal page changed. The main page decides the meaning.
func (s *Surfaces) OverlayPick(id string, instance uint64, key string, value string) error {
	s.mu.Lock()
	var open *OpenModal
	if s.modal != nil {
		open = &OpenModal{ID: s.modal.id, Instance: s.modal.instance}
	}
	s.mu.Unlock()
	if fields, dropped := OverlayPickDropped(open, id, instance, key); dropped {
		EmitHost(LevelInfo, "host.overlay.dropped", fields)
		return nil
	}
	s.Emit("overlay-pick", map[string]string{
		"id": id, "key": key, "value": value,
	})
	return nil
}

// OpenModal names the modal that a window shows: the id of its element and its instance.
type OpenModal struct {
	ID       string
	Instance uint64
}

// OverlayPickDropped tells whether the reply of the modal id and instance is dropped because that modal is not the open
// one (a closing modal still sends its last state report), and returns the fields of its record host.overlay.dropped.
func OverlayPickDropped(open *OpenModal, id string, instance uint64, key string) (map[string]any, bool) {
	if open != nil && open.ID == id && open.Instance == instance {
		return nil, false
	}
	shown := ""
	if open != nil {
		shown = open.ID
	}
	return map[string]any{"id": id, "instance": instance, "key": key, "open": shown}, true
}

// OverlayShow renders one shown element in a hidden child web view. The web view is shown after its document
// reports that it finished rendering. The input of the window waits from the show until the modal takes the keyboard, so a key
// pressed as the modal opens reaches the modal and not the view behind it (docs/spec/native-modals.md#keyboard); a show that
// fails ends that wait.
func (s *Surfaces) OverlayShow(req OverlayRequest) (Rect, error) {
	win, ok := s.window, s.window != nil
	if !ok {
		return Rect{}, errNoWindow
	}
	// The wait opens before the previous modal closes, so no input reaches the view behind the modals between them.
	mainThreadStep(func() { system.ModalHold(win.NativeWindow()) })
	s.mu.Lock()
	previous := s.modal
	s.mu.Unlock()
	if previous != nil {
		if err := s.hideModal(previous.id, false); err != nil {
			mainThreadStep(s.endModalHold)
			return Rect{}, fmt.Errorf("close previous modal: %w", err)
		}
	}
	at, err := s.showModal(win, req)
	if err != nil {
		s.mu.Lock()
		replaced := s.modal != nil
		s.mu.Unlock()
		// A modal that replaced this one while it loaded owns the wait of the input.
		if !replaced {
			mainThreadStep(s.endModalHold)
		}
		return Rect{}, err
	}
	return at, nil
}

// modalTerminated records that the WebContent process of the modal of the native web view viewID ended, which ends the first-frame
// wait of the modal, and ends the wait of the keys for a modal that had not taken the keyboard (docs/spec/native-modals.md#keyboard).
// It runs outside the UI thread.
func (s *Surfaces) modalTerminated(viewID uint64) {
	s.mu.Lock()
	ended := s.modal != nil && s.modal.view != nil && s.modal.view.id == viewID
	holding := false
	if ended {
		s.modal.ended = true
		holding = !s.modal.visible
	}
	s.mu.Unlock()
	if !ended {
		return
	}
	if holding {
		mainThreadStep(s.endModalHold)
	}
	s.modalPaintChanged()
}

// endModalHold ends the wait of the keys of the window for its modal. It runs on the main thread.
func (s *Surfaces) endModalHold() {
	if s.window != nil {
		system.ModalHoldEnd(s.window.NativeWindow())
	}
}

// modalInput is where the web view of a modal takes the pointer: the card of a menu, whose view is larger than the card by its
// shadow, so a press on the shadow reaches the view below and is a press outside the menu. It is nil for a dialog, whose view takes
// every point (docs/spec/native-modals.md).
func modalInput(mode string, card Rect, radius float64) []platform.TopLayerItem {
	if mode == "dialog" {
		return nil
	}
	return []platform.TopLayerItem{{X: card.X, Y: card.Y, W: card.W, H: card.H, Radius: radius}}
}

// takeModalInput gives the modal view its input area. It runs on the main thread.
func takeModalInput(view unsafe.Pointer, items []platform.TopLayerItem) {
	if items != nil {
		system.SetTopLayerItems(view, items)
	}
}

// showModal creates the hidden child web view of the element of req in win and sends its content.
func (s *Surfaces) showModal(win Frontend, req OverlayRequest) (Rect, error) {
	var at Rect
	var alignErr error
	mainThreadStep(func() { at, _, alignErr = aligned(win, req.Rect) })
	if alignErr != nil {
		return Rect{}, alignErr
	}
	s.mu.Lock()
	s.nextModal++
	instance := s.nextModal
	s.modal = &modal{
		id: req.ID, instance: instance, revision: 1,
		radius:  req.Radius,
		content: OverlayContent{Mode: req.Mode, Card: req.Card, Title: req.Title, CSS: req.CSS, ClassName: req.ClassName, HTML: req.HTML, Border: req.Border},
	}
	s.mu.Unlock()
	modalURL := "/overlay.html?id=" + url.QueryEscape(req.ID) + "&instance=" + fmt.Sprint(instance)
	view, err := newNativeWebview(s, nativeWebviewOptions{
		URL: modalURL, X: at.X, Y: at.Y, Width: at.W, Height: at.H,
		Hidden: true, Transparent: true,
		Name: "modal:" + req.ID,
	})
	if err != nil {
		s.mu.Lock()
		if s.modal != nil && s.modal.id == req.ID && s.modal.instance == instance {
			s.modal = nil
		}
		s.mu.Unlock()
		s.setBackground()
		return Rect{}, fmt.Errorf("create modal webview: %w", err)
	}
	mainThreadStep(func() {
		// The card rounds its own corners in the document, and the view around it has none.
		system.ConfigureModal(view.handle, req.Title, 0)
		takeModalInput(view.handle, modalInput(req.Mode, req.Card, req.Radius))
	})
	s.mu.Lock()
	if s.modal == nil || s.modal.id != req.ID || s.modal.instance != instance {
		s.mu.Unlock()
		view.Close()
		return Rect{}, fmt.Errorf("modal instance was replaced while loading")
	}
	s.modal.view = view
	s.mu.Unlock()
	s.modalPaintChanged()
	s.Emit("modal-content", ModalContentEvent{ID: req.ID, Instance: instance, Revision: 1,
		Content: OverlayContent{Mode: req.Mode, Card: req.Card, Title: req.Title,
			CSS: req.CSS, ClassName: req.ClassName, HTML: req.HTML, Border: req.Border}})
	return at, nil
}

// PlaceRequest is the new region of an open modal view. The page decides it. Dragging the card handle
// changes the position, and new content changes the size.
type PlaceRequest struct {
	ID   string `json:"id"`
	Rect Rect   `json:"rect"`
	Card Rect   `json:"card"`
}

// OverlayPlace changes the region of the child web view inside the main window.
func (s *Surfaces) OverlayPlace(req PlaceRequest) (Rect, error) {
	win, ok := s.window, s.window != nil
	if !ok {
		return Rect{}, errNoWindow
	}
	s.mu.Lock()
	live := s.modal
	if live == nil || live.id != req.ID {
		s.mu.Unlock()
		return Rect{}, nil
	}
	view := live.view
	instance := live.instance
	input := modalInput(live.content.Mode, req.Card, live.radius)
	s.mu.Unlock()
	if view == nil {
		return Rect{}, fmt.Errorf("modal webview is not ready for placement")
	}
	var at Rect
	var alignErr error
	mainThreadStep(func() {
		at, _, alignErr = aligned(win, req.Rect)
	})
	if alignErr != nil {
		return Rect{}, alignErr
	}
	view.SetBounds(at.X, at.Y, at.W, at.H)
	mainThreadStep(func() { takeModalInput(view.handle, input) })
	s.mu.Lock()
	if s.modal == nil || s.modal.id != req.ID || s.modal.instance != instance {
		s.mu.Unlock()
		return Rect{}, nil
	}
	s.modal.content.Card = req.Card
	s.modal.revision++
	revision := s.modal.revision
	s.mu.Unlock()
	event := map[string]any{"id": req.ID, "instance": instance, "revision": revision, "card": req.Card}
	s.Emit("modal-position", event)
	if err := emitModalEvent(view, "modal-position", event); err != nil {
		return Rect{}, err
	}
	s.windowChanged()
	return at, nil
}

// OverlayHide removes the child web view and returns the keyboard focus to the main web view.
func (s *Surfaces) OverlayHide(id string) error {
	return s.hideModal(id, true)
}

// hideModal removes the modal of id. release ends the wait of the input for the modal; a show that replaces the modal keeps the
// wait for its own modal.
func (s *Surfaces) hideModal(id string, release bool) error {
	s.mu.Lock()
	if s.modal == nil || s.modal.id != id {
		s.mu.Unlock()
		return nil
	}
	view := s.modal.view
	s.modal = nil
	s.mu.Unlock()
	mainThreadStep(func() {
		if view != nil {
			system.FocusModal(view.handle, false)
		}
		// A modal that closes before it took the keyboard gives the input back where the keyboard is.
		if release {
			s.endModalHold()
		}
	})
	if view != nil {
		view.Close()
	}
	s.modalPaintChanged()
	s.setBackground()
	s.windowChanged()
	return nil
}

// discardOverlay ends the background claims and modal of the previous
// workbench. Its callbacks are gone, so neither claim has a live owner.
func (s *Surfaces) discardOverlay() {
	s.mu.Lock()
	var view *nativeWebview
	if s.modal != nil {
		view = s.modal.view
	}
	s.modal = nil
	s.workbenchDialog = false
	// The dialog surface of the previous workbench ended with it; the native key wait ends below.
	s.dialogSurface = ""
	s.mu.Unlock()
	s.invoke(func() {
		s.dialogKeys = false
		s.endModalHold()
	})
	if view != nil {
		view.Close()
	}
	s.modalPaintChanged()
	s.setBackground()
	// The copies of the top layer belonged to the previous page; the new page draws its own.
	s.clearPageLayer()
}

// OverlayUpdate changes the content of an open modal without recreating the view. A modal whose controls change the page state
// is drawn again while it is open.
func (s *Surfaces) OverlayUpdate(req UpdateRequest) error {
	content := req.OverlayContent
	s.mu.Lock()
	ok := s.modal != nil && s.modal.id == req.ID
	var instance, revision uint64
	var view *nativeWebview
	if ok {
		instance = s.modal.instance
		view = s.modal.view
		s.modal.content = content
		s.modal.revision++
		revision = s.modal.revision
	}
	s.mu.Unlock()
	if !ok {
		return nil
	}
	if view == nil {
		return fmt.Errorf("modal content update without a native webview: %s", req.ID)
	}
	event := ModalContentEvent{ID: req.ID, Instance: instance, Revision: revision, Content: content}
	s.Emit("modal-content", event)
	if err := emitModalEvent(view, "modal-content", event); err != nil {
		return err
	}
	return nil
}

// emitModalEvent delivers an update through the child WebView bridge. A Wails window event is
// limited to the scope of the application WebView, so it cannot update a native child document reliably.
func emitModalEvent(view *nativeWebview, event string, data any) error {
	if view == nil {
		return fmt.Errorf("modal event %s has no native webview", event)
	}
	payload, err := json.Marshal(map[string]any{"event": event, "data": data})
	if err != nil {
		return fmt.Errorf("encode modal event %s: %w", event, err)
	}
	var dispatchErr error
	mainThreadStep(func() {
		if view.handle != nil {
			view.execJS("window.__soksakNative?.receive(" + string(payload) + ")")
			return
		}
		dispatchErr = fmt.Errorf("modal event %s targets a closed native webview", event)
	})
	return dispatchErr
}

// ModalContentEvent is the new content of one modal that the modal page receives.
type ModalContentEvent struct {
	Instance uint64         `json:"instance"`
	ID       string         `json:"id"`
	Revision uint64         `json:"revision"`
	Content  OverlayContent `json:"content"`
}

// RevisedContent is the content of a modal and the change number of that content.
type RevisedContent struct {
	Revision uint64         `json:"revision"`
	Content  OverlayContent `json:"content"`
}

// holdModalContent is called in a diagnostic build before the modal content reply of window s is sent. When a check
// holds the reply, it does not return until the reply is released. It is nil in other builds.
var holdModalContent func(s *Surfaces)

// diagnosticWindowClosed is called in a diagnostic build when window s closes, before its views close: it ends each
// diagnostic hold of the window (docs/spec/endpoint.md). It is nil in other builds.
var diagnosticWindowClosed func(s *Surfaces)

// diagnosticPageEnded is called in a diagnostic build when the main page of window s ends with its process: it ends each
// native wait of the window (docs/spec/endpoint.md). It is nil in other builds.
var diagnosticPageEnded func(s *Surfaces)

// ModalContent returns the content that a modal view requested after it loaded. For another modal, it returns empty content with number 0,
// and the modal page discards it.
func (s *Surfaces) ModalContent(id string, instance uint64) RevisedContent {
	var answer RevisedContent
	s.mu.Lock()
	if s.modal != nil && s.modal.id == id && s.modal.instance == instance {
		answer = RevisedContent{Revision: s.modal.revision, Content: s.modal.content}
	}
	s.mu.Unlock()
	if holdModalContent != nil {
		holdModalContent(s)
	}
	return answer
}

// ModalReady reveals this display only once. A notification that a removed document sent late does not reveal a new display of the same
// modal and does not move the focus.
func (s *Surfaces) ModalReady(id string, instance uint64) error {
	s.mu.Lock()
	live := s.modal
	first := live != nil && live.id == id && live.instance == instance && !live.shown
	current := live != nil && live.id == id && live.instance == instance
	view := (*nativeWebview)(nil)
	if first {
		view = live.view
	}
	if first {
		live.shown = true
	}
	s.mu.Unlock()
	if !first {
		if current {
			s.rendered(id)
			return nil
		}
		// A ready request of a modal that is not open came from a document that was removed. It changes nothing and is
		// recorded as a trace event, not as an error (docs/spec/host-contract.md#contract-cases).
		EmitHost(LevelDebug, "host.trace.modal.stale-ready", map[string]any{"modal": id, "instance": instance})
		return nil
	}
	if view == nil {
		return fmt.Errorf("modal ready without a native webview: %s", id)
	}
	s.setBackground()
	mainThreadStep(func() {
		system.ConfigureModal(view.handle, live.content.Title, 0)
		system.SetWebviewHidden(view.handle, false)
		system.FocusModal(view.handle, true)
		// The modal holds the keyboard, so the input that waited for it reaches it in its order.
		s.endModalHold()
	})
	// The revealed view presents its first frame next; host.window.presented waits for that paint, so its time is a time at which
	// the modal is on the screen. A view that closes before it presents calls nothing; its close or the end of its process ends the
	// wait of presented.
	started := system.AfterViewPresentation(view.handle, func() { s.modalPainted(id, instance) })
	s.mu.Lock()
	if s.modal == live {
		live.visible = true
		if !started {
			live.painted = true
		}
	}
	s.mu.Unlock()
	s.modalPaintChanged()
	s.rendered(id)
	return nil
}

// modalPainted records that the web view of the modal id and instance presented its frame.
func (s *Surfaces) modalPainted(id string, instance uint64) {
	s.mu.Lock()
	if s.modal != nil && s.modal.id == id && s.modal.instance == instance {
		s.modal.painted = true
	}
	s.mu.Unlock()
	s.modalPaintChanged()
}

// modalPaintChanged wakes the waits of host.window.presented: the open modal, its reveal or its paint changed.
func (s *Surfaces) modalPaintChanged() {
	s.mu.Lock()
	close(s.modalPaintChange)
	s.modalPaintChange = make(chan struct{})
	s.mu.Unlock()
}

// waitForModalPaint blocks until the open modal presented its first frame or no modal is open, and wakes at each change of the
// modal state for a new look. A modal that is still loading holds the wait, because the screen that presented reports comes after
// the paint of the modal it opens. It has no time limit: the end of the process of the modal document ends it with a failure, the
// close of the window and the end of its page process end it with 1003, and the end of ctx ends it with an error. Each end is
// recorded before the wake, so an end before the wait reads the state ends it the same way.
func (s *Surfaces) waitForModalPaint(ctx context.Context) error {
	return s.waitForModalPaintUntil(ctx, nil)
}

// waitForModalPaintUntil is waitForModalPaint that also ends when pageEnds closes, with the end of the host calls of the page; a
// nil pageEnds never closes.
func (s *Surfaces) waitForModalPaintUntil(ctx context.Context, pageEnds <-chan struct{}) error {
	ends, ended := s.waitEnd()
	if ended != "" {
		return waitEndError(ended)
	}
	for {
		s.mu.Lock()
		current := s.modal
		var paint chan struct{}
		waiting := current != nil && !current.painted
		failed := waiting && current.ended
		var id string
		if waiting {
			paint = s.modalPaintChange
			id = current.id
		}
		s.mu.Unlock()
		if !waiting {
			return nil
		}
		if failed {
			return rpcError(codeHandler, "the document of the modal %s ended before it presented its first frame", id)
		}
		select {
		case <-paint:
		case <-ends:
			return waitEndError(s.lastWaitEnd())
		case <-pageEnds:
			return waitEndError(s.lastPageCallEndText())
		case <-ctx.Done():
			return connectionEnded()
		}
	}
}

// rendered reports that the modal document finished rendering. Only this notification can confirm whether the updated content reached that document,
// so it is also kept in the diagnostic record.
func (s *Surfaces) rendered(id string) {
	s.Emit("modal-rendered", id)
	s.note("diagnostics: modal rendered " + id)
	s.windowChanged()
}

// placedDialog records the dialog surface that the placement shows, a view whose held start value dialog is not null (heldDialog), and
// applies the blur when it changes.
// The dialog state of the host derives it from the placed surfaces, because the workbench reports no other state of a dialog surface
// (docs/spec/plugins.md#dialogs). Call it on the UI thread.
func (s *Surfaces) placedDialog(placed []Placement) {
	dialog := ""
	for _, placement := range placed {
		if placement.Visible && s.heldDialog(placement.ID) {
			dialog = placement.ID
		}
	}
	s.mu.Lock()
	changed := s.dialogSurface != dialog
	s.dialogSurface = dialog
	s.mu.Unlock()
	if !changed {
		return
	}
	// The placement that first shows the dialog starts a key wait of the window, so a key that the person presses as the dialog
	// opens waits for the dialog instead of going to the view behind it; a dialog that ends before it took the keyboard ends the
	// wait, which gives the keys to the last keyboard move.
	if dialog != "" && !s.dialogKeys {
		s.dialogKeys = true
		if s.window != nil {
			system.ModalHold(s.window.NativeWindow())
		}
	} else if dialog == "" {
		s.endDialogKeys()
	}
	s.setBackground()
}

// dialogKeysFocused ends the key wait of the dialog surface when surface, which took the keyboard, is that dialog surface: the
// workbench gives the dialog the keyboard after the placement that shows it has presented, so the keys that waited go to the dialog
// in their order. Call it on the UI thread after the keyboard move.
func (s *Surfaces) dialogKeysFocused(surface string) {
	s.mu.Lock()
	dialog := s.dialogSurface
	s.mu.Unlock()
	if surface == dialog {
		s.endDialogKeys()
	}
}

// endDialogKeys ends the key wait of the dialog surface when one waits. Call it on the UI thread.
func (s *Surfaces) endDialogKeys() {
	if !s.dialogKeys {
		return
	}
	s.dialogKeys = false
	s.endModalHold()
}

// backgroundOf tells whether the regions of surface are blurred: while a dialog is open, every region but those of the dialog surface.
func (s *Surfaces) backgroundOf(surface string) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.dialogLocked() && surface != s.dialogSurface
}

func (s *Surfaces) dialog() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.dialogLocked()
}

// dialogLocked is the dialog state with s.mu held: a dialog of the workbench, a native modal of the mode dialog, or a shown dialog surface.
func (s *Surfaces) dialogLocked() bool {
	return s.workbenchDialog || s.modal != nil && s.modal.content.Mode == "dialog" || s.dialogSurface != ""
}

// DialogBackground is the argument of SetDialogBackground: whether the dialog is open and the radius of the blur in px, the chrome
// metric scrim-blur of the design, which an open dialog needs (docs/spec/hosts.md#native-views).
type DialogBackground struct {
	Enabled bool    `json:"enabled"`
	Radius  float64 `json:"radius"`
}

// validate refuses an open dialog without a positive finite radius.
func (r DialogBackground) validate() error {
	if r.Enabled && !(r.Radius > 0 && !math.IsInf(r.Radius, 0)) {
		return fmt.Errorf("setDialogBackground: an open dialog needs a positive radius in px, not %v", r.Radius)
	}
	return nil
}

// SetDialogBackground tells whether a dialog that the workbench draws itself is open, which blurs the documents as a modal web view
// of the mode dialog does. The mygo host calls it (docs/spec/hosts.md#native-views).
func (h *Host) SetDialogBackground(ctx context.Context, requestJSON json.RawMessage) error {
	request, err := argument[DialogBackground]("request", requestJSON)
	if err != nil {
		return err
	}
	if err := request.validate(); err != nil {
		return err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return err
	}
	if request.Enabled {
		s.setWorkbenchDialogRadius(request.Radius)
	}
	s.setWorkbenchDialog(request.Enabled)
	return nil
}

// setWorkbenchDialogRadius records the radius of the blur that the workbench reported with its dialog.
func (s *Surfaces) setWorkbenchDialogRadius(radius float64) {
	s.mu.Lock()
	s.workbenchDialogRadius = radius
	s.mu.Unlock()
}

// dialogRadius is the radius of the blur that the workbench reported last, or 0 before any report.
func (s *Surfaces) dialogRadius() float64 {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.workbenchDialogRadius
}

// setWorkbenchDialog records whether a dialog that the workbench draws itself is open and blurs the documents to match.
func (s *Surfaces) setWorkbenchDialog(enabled bool) {
	s.mu.Lock()
	s.workbenchDialog = enabled
	s.mu.Unlock()
	s.invoke(func() {
		// Read the combined owners in the UI step that updates native state.
		s.setDocumentsBackground(s.dialog())
	})
}

// setBackground publishes current combined dialog ownership on the UI thread.
// Ending one claim must not clear another owner's background.
func (s *Surfaces) setBackground() {
	s.invoke(func() {
		enabled := s.dialog()
		if win, ok := s.window, s.window != nil; ok {
			win.CallWorkbench(fmt.Sprintf("window.__soksakBackground = %t", enabled))
		}
		s.setDocumentsBackground(enabled)
	})
}
