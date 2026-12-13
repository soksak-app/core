package host

import (
	"encoding/json"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A dialog that the workbench draws itself blurs the documents of the window and each document created while it is open.
// contract: modal.dialog-blurs-each-document-and-image-region
func TestAWorkbenchDialogBlursTheDocuments(t *testing.T) {
	probe := newRegionsProbe(t)
	s := &Surfaces{invoke: func(work func()) { work() }, documents: NewDocuments(), images: NewImages()}
	key := DocumentKey{Surface: "tab-1", Name: "page"}
	if err := s.documents.Reserve(key); err != nil {
		t.Fatal(err)
	}
	s.documents.Set(key, probe.document)
	if s.dialog() {
		t.Fatal("a dialog is open before the workbench tells of one")
	}
	runOnMainThread(func() { s.setWorkbenchDialog(true) })
	if !s.dialog() || !probe.documentBlurred(t) {
		t.Fatalf("with a dialog open the state is %v and the document has the background %v", s.dialog(), probe.documentBlurred(t))
	}
	runOnMainThread(func() { s.setWorkbenchDialog(false) })
	if s.dialog() || probe.documentBlurred(t) {
		t.Fatalf("after the dialog the state is %v and the document has the background %v", s.dialog(), probe.documentBlurred(t))
	}
}

// A workbench's dialog claim belongs to that workbench, not to the persistent
// native window. Its successor must not inherit a claim that no longer exists.
// contract: modal.workbench-dialog.new-workbench-ends-the-claim
func TestAWorkbenchStartingEndsItsPredecessorsDialogBackground(t *testing.T) {
	probe := newRegionsProbe(t)
	s := NewSurfaces(nil, sidecarSessionSurfaces(t).sidecars)
	s.invoke = func(work func()) { work() }
	s.reloadCancelLayout = func() error { return nil }
	s.reloadKeysPageEnded = func() {}
	s.reloadHideSurface = func(unsafe.Pointer, bool) {}
	s.reloadCloseImage = func(unsafe.Pointer) {}
	s.events = func(string, any) {}
	owner := &Host{windows: map[uint]*Surfaces{1: s}, workspace: NewWorkspace(t.TempDir()),
		relay: &Relay[relayTarget]{waiting: map[uint64]*relayWaiter[relayTarget]{}}}
	s.host = owner
	key := DocumentKey{Surface: "tab-old", Name: "page"}
	if err := s.documents.Reserve(key); err != nil {
		t.Fatal(err)
	}
	s.documents.Set(key, probe.document)
	imageKey := ImageKey{Surface: "tab-old", Name: "view"}
	if err := s.images.Reserve(imageKey, &ImageOwner{SidecarName: "fixture-sidecar", SidecarOwner: s}); err != nil {
		t.Fatal(err)
	}
	if !s.images.Set(imageKey, probe.image) {
		t.Fatal("image registration failed")
	}
	runOnMainThread(func() { s.setWorkbenchDialog(true) })
	if !s.dialog() || !probe.documentBlurred(t) || !probe.imageBlurred(t) {
		t.Fatal("the predecessor's dialog did not own the initial native backgrounds")
	}
	var starting error
	runOnMainThread(func() { starting = owner.pageStarting(s) })
	if starting != nil {
		t.Fatal(starting)
	}
	if s.dialog() {
		t.Error("the successor inherited its predecessor's dialog claim")
	}
	if probe.documentBlurred(t) || probe.imageBlurred(t) {
		t.Error("the predecessor's native document/image backgrounds were not cleared")
	}
	newImage := probe.moreImage(t, "successor")
	newKey := ImageKey{Surface: "tab-new", Name: "view"}
	if err := s.images.Reserve(newKey, &ImageOwner{SidecarName: "fixture-sidecar", SidecarOwner: s}); err != nil {
		t.Fatal(err)
	}
	if !s.images.Set(newKey, newImage) {
		t.Fatal("successor image registration failed")
	}
	// This is the same registration-time policy call as attachImage, after Set.
	runOnMainThread(func() { s.seatImageBackground("tab-1", newImage) })
	var blurred bool
	runOnMainThread(func() { blurred = nativeImageBlurred(t, newImage) })
	if blurred {
		t.Error("the successor's new image was blurred without a dialog")
	}
}

// contract: modal.workbench-dialog.end-keeps-a-modal-dialog-background
func TestEndingAWorkbenchDialogPreservesACurrentNativeDialogBackground(t *testing.T) {
	probe := newRegionsProbe(t)
	s := &Surfaces{invoke: func(work func()) { work() }, documents: NewDocuments(), images: NewImages()}
	key := ImageKey{Surface: "tab-current", Name: "view"}
	if err := s.images.Reserve(key, &ImageOwner{SidecarName: "fixture-sidecar", SidecarOwner: s}); err != nil {
		t.Fatal(err)
	}
	if !s.images.Set(key, probe.image) {
		t.Fatal("image registration failed")
	}
	s.modal = &modal{content: OverlayContent{Mode: "dialog"}}
	runOnMainThread(func() {
		s.setWorkbenchDialog(true)
		s.setWorkbenchDialog(false)
	})
	if !s.dialog() {
		t.Error("the native dialog lost its independent background claim")
	}
	if !probe.imageBlurred(t) {
		t.Error("ending the workbench dialog unblurred the image under a current native dialog")
	}
}

// A dialog surface that a placement shows is a dialog of the window: the host blurs every document and image region of the other
// surfaces and none of the dialog surface, and a placement without the dialog surface ends the blur (docs/spec/plugins.md#dialogs).
// contract: modal.dialog-surface-blurs-the-other-documents
func TestAPlacedDialogSurfaceBlursTheOtherDocumentsButNotItsOwn(t *testing.T) {
	probe := newRegionsProbe(t)
	s := &Surfaces{invoke: func(work func()) { work() }, documents: NewDocuments(), images: NewImages()}
	documentKey := DocumentKey{Surface: "tab-1", Name: "page"}
	if err := s.documents.Reserve(documentKey); err != nil {
		t.Fatal(err)
	}
	s.documents.Set(documentKey, probe.document)
	imageKey := ImageKey{Surface: "dialog/main/probe/edit", Name: "viewer"}
	if err := s.images.Reserve(imageKey, &ImageOwner{SidecarName: "viewer-sidecar", SidecarOwner: imageStatusTestOwner{}}); err != nil {
		t.Fatal(err)
	}
	s.images.Set(imageKey, probe.image)
	holdView(s, "tab-1", "null")
	holdView(s, "dialog/main/probe/edit", `{"name":"edit","opener":"tab-1"}`)
	runOnMainThread(func() {
		s.placedDialog([]Placement{{ID: "tab-1", Visible: true}, {ID: "dialog/main/probe/edit", Visible: true}})
	})
	if !s.dialog() || !probe.documentBlurred(t) || probe.imageBlurred(t) {
		t.Fatalf("with the dialog surface shown the state is %v, the other document has the background %v and the region of the dialog %v",
			s.dialog(), probe.documentBlurred(t), probe.imageBlurred(t))
	}
	if s.backgroundOf("dialog/main/probe/edit") || !s.backgroundOf("tab-1") {
		t.Fatal("a region made for the dialog surface is blurred or a region made for another surface is not")
	}
	runOnMainThread(func() {
		s.placedDialog([]Placement{{ID: "tab-1", Visible: true}, {ID: "dialog/main/probe/edit", Visible: false}})
	})
	if s.dialog() || probe.documentBlurred(t) {
		t.Fatalf("with the dialog surface hidden the state is %v and the document has the background %v", s.dialog(), probe.documentBlurred(t))
	}
}

// The placement that first shows a dialog surface starts a key wait of the window, which the keyboard of the dialog surface ends, so the
// keys that waited go to the dialog; a placement that hides the dialog before it took the keyboard ends the wait too
// (docs/spec/plugins.md#dialogs).
// contract: keyboard.dialog-surface-key-wait
func TestTheKeysWaitForTheDialogSurfaceUntilItTakesTheKeyboard(t *testing.T) {
	s := &Surfaces{invoke: func(work func()) { work() }, documents: NewDocuments(), images: NewImages()}
	holdView(s, "tab-1", "null")
	holdView(s, "dialog/main/probe/edit", `{"name":"edit","opener":"tab-1"}`)
	shown := []Placement{{ID: "tab-1", Visible: true}, {ID: "dialog/main/probe/edit", Visible: true}}
	s.placedDialog(shown)
	if !s.dialogKeys {
		t.Fatal("the first placement of the dialog surface starts no key wait")
	}
	s.placedDialog(shown)
	s.dialogKeysFocused("tab-1")
	if !s.dialogKeys {
		t.Fatal("a placement of the shown dialog or the keyboard of another surface ended the key wait")
	}
	s.dialogKeysFocused("dialog/main/probe/edit")
	if s.dialogKeys {
		t.Fatal("the keyboard of the dialog surface does not end the key wait")
	}
	s.placedDialog(shown)
	if s.dialogKeys {
		t.Fatal("a later placement of the same dialog starts another key wait")
	}
	s.placedDialog(nil)
	s.placedDialog(shown)
	s.placedDialog(nil)
	if s.dialogKeys {
		t.Fatal("a placement without the dialog surface leaves its key wait")
	}
}

// holdView records the view of surface with the start value dialog, the JSON text of {name, opener} or null, as a sync of the surfaces
// records it.
func holdView(s *Surfaces, surface, dialog string) {
	s.viewRecords().track(surface, nil, "probe", "ui/page.html", true).start = ViewStart{Dialog: json.RawMessage(dialog)}
}

// The host takes a placed surface as the dialog surface of the window by the start value dialog of its view, never by the form of its id
// (docs/spec/exposure.md#surface-ids): a shown surface whose start value dialog is set blurs and starts the key wait whatever its id, and a
// shown tab whose id starts with dialog/ and whose start value dialog is null does neither.
// contract: modal.dialog-surface-is-keyed-by-its-start-value
func TestTheHostKeysADialogSurfaceByItsStartValue(t *testing.T) {
	s := &Surfaces{invoke: func(work func()) { work() }, documents: NewDocuments(), images: NewImages()}
	holdView(s, "dialog/x/y/z", "null")
	holdView(s, "tab-dialog", `{"name":"@modal","opener":"core"}`)
	runOnMainThread(func() {
		s.placedDialog([]Placement{{ID: "dialog/x/y/z", Visible: true}})
	})
	if s.dialog() || s.dialogKeys || s.dialogSurface != "" {
		t.Fatalf("a tab of the form of a dialog id is a dialog: state %v, key wait %v, surface %q", s.dialog(), s.dialogKeys, s.dialogSurface)
	}
	runOnMainThread(func() {
		s.placedDialog([]Placement{{ID: "dialog/x/y/z", Visible: true}, {ID: "tab-dialog", Visible: true}})
	})
	if !s.dialog() || !s.dialogKeys || s.dialogSurface != "tab-dialog" {
		t.Fatalf("a surface with the start value dialog is no dialog: state %v, key wait %v, surface %q", s.dialog(), s.dialogKeys, s.dialogSurface)
	}
	runOnMainThread(func() {
		s.placedDialog([]Placement{{ID: "dialog/x/y/z", Visible: true}})
	})
	if s.dialog() || s.dialogKeys {
		t.Fatalf("a placement without the dialog surface leaves the state %v and the key wait %v", s.dialog(), s.dialogKeys)
	}
}

// setDialogBackground carries the radius of the blur, scrim-blur of the design in px: an open dialog needs a positive radius, and the
// host keeps the last radius for its native blur (docs/spec/hosts.md#native-views).
// contract: modal.workbench-dialog.background-carries-the-radius
func TestADialogBackgroundCarriesTheRadius(t *testing.T) {
	var request DialogBackground
	if err := json.Unmarshal([]byte(`{"enabled": true, "radius": 3}`), &request); err != nil || !request.Enabled || request.Radius != 3 {
		t.Fatalf("the request reads as %+v (%v)", request, err)
	}
	if err := request.validate(); err != nil {
		t.Fatalf("a dialog of radius 3 is refused: %v", err)
	}
	for _, refused := range []DialogBackground{{Enabled: true}, {Enabled: true, Radius: -1}} {
		if refused.validate() == nil {
			t.Fatalf("an open dialog of radius %v is taken", refused.Radius)
		}
	}
	if err := (DialogBackground{}).validate(); err != nil {
		t.Fatalf("the end of a dialog needs no radius: %v", err)
	}
	s := &Surfaces{invoke: func(work func()) {}, documents: NewDocuments(), images: NewImages()}
	s.setWorkbenchDialogRadius(5)
	if got := s.dialogRadius(); got != 5 {
		t.Fatalf("the host keeps the radius %v, not 5", got)
	}
}

// The web view of a menu holds the shadow of its card, so it takes the pointer only on the card; a dialog takes every point.
// contract: modal.menu-takes-the-pointer-on-its-card
func TestAMenuTakesThePointerOnlyOnItsCard(t *testing.T) {
	input := modalInput("menu", Rect{X: 16, Y: 10, W: 173.5, H: 92}, 8)
	want := platform.TopLayerItem{X: 16, Y: 10, W: 173.5, H: 92, Radius: 8}
	if len(input) != 1 || input[0] != want {
		t.Fatalf("the input area of a menu is %v, not its card %v", input, want)
	}
	if input := modalInput("dialog", Rect{W: 100, H: 50}, 0); input != nil {
		t.Fatalf("a dialog is limited to %v", input)
	}
}
