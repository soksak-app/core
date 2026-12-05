package host_test

import (
	"errors"
	"reflect"
	"strings"
	"testing"
	"unsafe"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// contract: window-close.surfaces.closes-regions-then-surface
func TestClosingAWindowClosesEachSurfaceAfterItsRegions(t *testing.T) {
	var document1, image1, surface1, document2, surface2 int
	documents := host.NewDocuments()
	streams := host.NewDocumentStreams()
	images := host.NewImages()
	for key, handle := range map[host.DocumentKey]unsafe.Pointer{
		{Surface: "tab-1", Name: "page"}: unsafe.Pointer(&document1),
		{Surface: "tab-2", Name: "page"}: unsafe.Pointer(&document2),
	} {
		if err := documents.Reserve(key); err != nil {
			t.Fatal(err)
		}
		if !documents.Set(key, handle) {
			t.Fatalf("document %v was not attached", key)
		}
	}
	// A document region that is being created has no handle to close.
	pending := host.DocumentKey{Surface: "tab-2", Name: "pending"}
	if err := documents.Reserve(pending); err != nil {
		t.Fatal(err)
	}
	view := host.ImageKey{Surface: "tab-1", Name: "view"}
	if err := images.Reserve(view, &host.ImageOwner{SidecarName: "sidecar", SidecarOwner: support.NewSidecarRecorder(t, "")}); err != nil {
		t.Fatal(err)
	}
	if !images.Set(view, unsafe.Pointer(&image1)) {
		t.Fatal("the image was not attached")
	}
	surfaces := map[string]unsafe.Pointer{"tab-2": unsafe.Pointer(&surface2), "tab-1": unsafe.Pointer(&surface1)}
	var closed []host.WindowNative
	err := host.CloseWindowSurfaces(surfaces, documents, streams, images, func(native host.WindowNative) error {
		closed = append(closed, native)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	want := []host.WindowNative{
		{Kind: host.WindowNativeDocument, Handle: unsafe.Pointer(&document1)},
		{Kind: host.WindowNativeImage, Handle: unsafe.Pointer(&image1)},
		{Kind: host.WindowNativeSurface, Handle: unsafe.Pointer(&surface1)},
		{Kind: host.WindowNativeDocument, Handle: unsafe.Pointer(&document2)},
		{Kind: host.WindowNativeSurface, Handle: unsafe.Pointer(&surface2)},
	}
	if !reflect.DeepEqual(closed, want) {
		t.Fatalf("closed %v, want %v", closed, want)
	}
	if names := documents.Names(); len(names) != 0 {
		t.Fatalf("the closed surfaces keep document names %v", names)
	}
	if err := documents.Reserve(pending); err != nil {
		t.Fatalf("the closed surface keeps its pending document name: %v", err)
	}
	if left := images.RemoveSurface("tab-1"); len(left) != 0 {
		t.Fatalf("the closed surface keeps %d images", len(left))
	}
}

// contract: window-close.surfaces.reports-every-failure
func TestClosingAWindowReportsEveryFailureAndClosesTheRest(t *testing.T) {
	var document1, surface1, surface2 int
	documents := host.NewDocuments()
	streams := host.NewDocumentStreams()
	images := host.NewImages()
	key := host.DocumentKey{Surface: "tab-1", Name: "page"}
	if err := documents.Reserve(key); err != nil {
		t.Fatal(err)
	}
	if !documents.Set(key, unsafe.Pointer(&document1)) {
		t.Fatal("the document was not attached")
	}
	surfaces := map[string]unsafe.Pointer{"tab-1": unsafe.Pointer(&surface1), "tab-2": unsafe.Pointer(&surface2)}
	var closed []host.WindowNative
	err := host.CloseWindowSurfaces(surfaces, documents, streams, images, func(native host.WindowNative) error {
		closed = append(closed, native)
		switch {
		case native.Kind == host.WindowNativeDocument:
			return errors.New("document failed")
		case native.Handle == unsafe.Pointer(&surface2):
			return errors.New("surface failed")
		}
		return nil
	})
	want := []host.WindowNative{
		{Kind: host.WindowNativeDocument, Handle: unsafe.Pointer(&document1)},
		{Kind: host.WindowNativeSurface, Handle: unsafe.Pointer(&surface1)},
		{Kind: host.WindowNativeSurface, Handle: unsafe.Pointer(&surface2)},
	}
	if !reflect.DeepEqual(closed, want) {
		t.Fatalf("closed %v, want %v", closed, want)
	}
	if err == nil || !strings.Contains(err.Error(), "document failed") || !strings.Contains(err.Error(), "surface failed") {
		t.Fatalf("error %v, want both failures", err)
	}
}

// A surface that a sync removes closes through the sequence that the window close runs for each surface: its document regions and
// image regions first, while the surface that holds them is open, and then the surface.
// contract: surfaces.sync.removed-surface-closes-regions-then-surface
func TestASurfaceThatTheSyncRemovesClosesAfterItsRegions(t *testing.T) {
	var document1, image1, surface1, document2 int
	documents := host.NewDocuments()
	images := host.NewImages()
	for key, handle := range map[host.DocumentKey]unsafe.Pointer{
		{Surface: "tab-1", Name: "page"}: unsafe.Pointer(&document1),
		{Surface: "tab-2", Name: "page"}: unsafe.Pointer(&document2),
	} {
		if err := documents.Reserve(key); err != nil {
			t.Fatal(err)
		}
		if !documents.Set(key, handle) {
			t.Fatalf("document %v was not attached", key)
		}
	}
	view := host.ImageKey{Surface: "tab-1", Name: "view"}
	if err := images.Reserve(view, &host.ImageOwner{SidecarName: "sidecar", SidecarOwner: support.NewSidecarRecorder(t, "")}); err != nil {
		t.Fatal(err)
	}
	if !images.Set(view, unsafe.Pointer(&image1)) {
		t.Fatal("the image was not attached")
	}
	var closed []host.WindowNative
	failures := host.CloseSurfaceNatives("tab-1", unsafe.Pointer(&surface1), documents, images, func(native host.WindowNative) error {
		closed = append(closed, native)
		return nil
	})
	if len(failures) != 0 {
		t.Fatal(failures)
	}
	want := []host.WindowNative{
		{Kind: host.WindowNativeDocument, Handle: unsafe.Pointer(&document1)},
		{Kind: host.WindowNativeImage, Handle: unsafe.Pointer(&image1)},
		{Kind: host.WindowNativeSurface, Handle: unsafe.Pointer(&surface1)},
	}
	if !reflect.DeepEqual(closed, want) {
		t.Fatalf("closed %v, want %v", closed, want)
	}
	if names := documents.Names(); !reflect.DeepEqual(names, map[uint64]host.DocumentKey{uint64(uintptr(unsafe.Pointer(&document2))): {Surface: "tab-2", Name: "page"}}) {
		t.Fatalf("the removal of one surface leaves the documents %v", names)
	}
	if left := images.RemoveSurface("tab-1"); len(left) != 0 {
		t.Fatalf("the removed surface keeps %d images", len(left))
	}
}

// contract: surfaces.sync.removed-surface-closes-regions-then-surface
func TestASurfaceThatTheSyncRemovesReportsEveryFailureAndClosesTheRest(t *testing.T) {
	var document1, surface1 int
	documents := host.NewDocuments()
	images := host.NewImages()
	key := host.DocumentKey{Surface: "tab-1", Name: "page"}
	if err := documents.Reserve(key); err != nil {
		t.Fatal(err)
	}
	if !documents.Set(key, unsafe.Pointer(&document1)) {
		t.Fatal("the document was not attached")
	}
	var closed []host.WindowNative
	failures := host.CloseSurfaceNatives("tab-1", unsafe.Pointer(&surface1), documents, images, func(native host.WindowNative) error {
		closed = append(closed, native)
		return errors.New(native.Kind.String() + " failed")
	})
	want := []host.WindowNative{
		{Kind: host.WindowNativeDocument, Handle: unsafe.Pointer(&document1)},
		{Kind: host.WindowNativeSurface, Handle: unsafe.Pointer(&surface1)},
	}
	if !reflect.DeepEqual(closed, want) {
		t.Fatalf("closed %v, want %v", closed, want)
	}
	wantFailures := []string{
		`surface "tab-1": closing the document region: document region failed`,
		`surface "tab-1": closing the surface: surface failed`,
	}
	if !reflect.DeepEqual(failures, wantFailures) {
		t.Fatalf("failures %q, want %q", failures, wantFailures)
	}
}

// The native window of a window is read in the UI thread step that uses that window. A window that the destroy of Wails closed before that step is
// not passed to native code and is answered with 1003.
// contract: window-close.native-window.used-in-reading-step
func TestACloseBeforeTheNativeStepDoesNotReachNativeCode(t *testing.T) {
	const open = platform.Window(1)
	native := open
	// The UI thread of the test. Work sent by other threads runs in order before the next step runs.
	var pending []func()
	invoke := func(step func()) {
		queued := pending
		pending = nil
		for _, task := range queued {
			task()
		}
		step()
	}
	var used []platform.Window
	use := func(window platform.Window) error {
		used = append(used, window)
		return nil
	}
	if err := host.UseNativeWindow(invoke, "w2", func() platform.Window { return native }, use); err != nil {
		t.Fatalf("an open window: %v", err)
	}
	// After the endpoint found the window, the UI thread handles the destroy of that window. The destroy sets the native window to zero.
	pending = append(pending, func() { native = 0 })
	err := host.UseNativeWindow(invoke, "w2", func() platform.Window { return native }, use)
	var coded *host.RPCError
	if !errors.As(err, &coded) || coded.Code != 1003 || coded.Message != `window "w2" does not exist` {
		t.Fatalf("a window closed before the step: %v", err)
	}
	if len(used) != 1 || used[0] != open {
		t.Fatalf("native code received %v, want only the open window %v", used, open)
	}
}
