//go:build linux

package linux

import (
	"fmt"
	"reflect"
	"testing"
	"unsafe"

	"github.com/ebitengine/purego"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A surface host and a shape that the library refuses are errors of the host and not nil handles: the library writes its reason
// to the application log and returns NULL.
// contract: platform.linux.refused-surface-host-or-shape-is-an-error
func TestASurfaceHostAndAShapeThatTheLibraryRefusesAreErrors(t *testing.T) {
	savedSurface, savedShape := mainSpSurfaceCreate, shapeCreate
	t.Cleanup(func() { mainSpSurfaceCreate, shapeCreate = savedSurface, savedShape })
	mainSpSurfaceCreate = func(uintptr) unsafe.Pointer { return nil }
	shapeCreate = func(uintptr, float64, float64, float64, float64) unsafe.Pointer { return nil }
	if surface, err := (implementation{}).CreateSurface(1); err == nil {
		t.Fatalf("a refused surface host answered %p without an error", surface)
	}
	if shape, err := (implementation{}).CreateShape(1, 0, 0, 10, 10); err == nil {
		t.Fatalf("a refused shape answered %p without an error", shape)
	}
}

// The frame of a surface host is the four values that the library writes: x, y, width and height.
// contract: platform.linux.surface-host-frame-is-the-frame-of-the-library
func TestTheFrameOfASurfaceHostIsTheFrameThatTheLibraryWrites(t *testing.T) {
	saved := mainWebviewGetFrame
	t.Cleanup(func() { mainWebviewGetFrame = saved })
	mainWebviewGetFrame = func(_ unsafe.Pointer, out *float64) {
		copy(unsafe.Slice(out, 4), []float64{20, 31, 100, 60})
	}
	surface := unsafe.Pointer(new(byte))
	if got, want := (implementation{}).SurfaceFrame(surface), (platform.Rect{X: 20, Y: 31, W: 100, H: 60}); got != want {
		t.Fatalf("the surface host has the frame %v, want %v", got, want)
	}
}

// The window overlays reach the library as five values per visible overlay, and a window without a registered main web view is
// refused before the library.
// contract: platform.linux.window-overlays-are-given-to-the-library
func TestTheWindowOverlaysReachTheLibraryAsTheirVisibleRectangles(t *testing.T) {
	saved := mainSpSurfaceSetWindowOverlays
	t.Cleanup(func() { mainSpSurfaceSetWindowOverlays = saved })
	var given []float64
	mainSpSurfaceSetWindowOverlays = func(_ unsafe.Pointer, rects *float64, count uint64) {
		if count > 0 {
			given = append([]float64(nil), unsafe.Slice(rects, count*5)...)
		}
	}
	overlays := []platform.WindowOverlay{{X: 1, Y: 2, W: 3, H: 4, Visible: true}, {X: 5, Y: 6, W: 7, H: 8}}
	main := unsafe.Pointer(new(byte))
	if err := (implementation{}).SetWindowOverlays(main, overlays); err != nil {
		t.Fatal(err)
	}
	if want := platform.VisibleWindowOverlayRects(overlays); !reflect.DeepEqual(given, want) {
		t.Fatalf("the library received the window overlays %v, want %v", given, want)
	}
	if err := (implementation{}).SetWindowOverlays(nil, overlays); err == nil {
		t.Fatal("window overlays without a main web view were not refused")
	}
}

// The fit of a region to the device pixels is the rectangle and the scale factor that the library writes, in that order.
// contract: platform.linux.region-fit-is-the-answer-of-the-library
func TestTheFitOfARegionIsTheRectangleAndTheScaleThatTheLibraryWrites(t *testing.T) {
	saved := modalAligned
	t.Cleanup(func() { modalAligned = saved })
	var asked [5]float64
	modalAligned = func(window uintptr, x, y, width, height float64, out *float64) {
		asked = [5]float64{float64(window), x, y, width, height}
		copy(unsafe.Slice(out, 5), []float64{10.5, 21, 100, 50, 2})
	}
	got, scale, err := (implementation{}).AlignRect(7, platform.Rect{X: 10.4, Y: 20.6, W: 100.2, H: 50.7})
	if err != nil {
		t.Fatalf("the fit failed: %v", err)
	}
	if asked != [5]float64{7, 10.4, 20.6, 100.2, 50.7} {
		t.Fatalf("the library was asked %v", asked)
	}
	if got != (platform.Rect{X: 10.5, Y: 21, W: 100, H: 50}) || scale != 2 {
		t.Fatalf("the fit answered %+v with the scale %v", got, scale)
	}
}

// A native web view that the library refuses is an error of the host and not a nil handle: the library writes its reason to the
// application log and returns NULL.
// contract: platform.linux.refused-native-web-view-is-an-error
func TestANativeWebViewThatTheLibraryRefusesIsAnError(t *testing.T) {
	saved := nativeWebviewCreate
	t.Cleanup(func() { nativeWebviewCreate = saved })
	nativeWebviewCreate = func(uintptr, uint64, string, string, float64, float64, float64, float64, bool, bool) unsafe.Pointer {
		return nil
	}
	if view, err := (implementation{}).CreateWebview(1, platform.WebviewOptions{Identifier: 3}); err == nil {
		t.Fatalf("a refused native web view answered %p without an error", view)
	}
}

// The creation gives the library the window and each value of the options in the order of nativeWebviewCreate.
// contract: platform.linux.native-web-view-creation-gives-its-values
func TestTheCreationOfANativeWebViewGivesTheLibraryItsValues(t *testing.T) {
	saved := nativeWebviewCreate
	t.Cleanup(func() { nativeWebviewCreate = saved })
	view := unsafe.Pointer(new(byte))
	var asked []any
	nativeWebviewCreate = func(window uintptr, identifier uint64, name, script string, x, y, width, height float64, hidden,
		transparent bool) unsafe.Pointer {
		asked = []any{window, identifier, name, script, x, y, width, height, hidden, transparent}
		return view
	}
	got, err := (implementation{}).CreateWebview(9, platform.WebviewOptions{Identifier: 4, Name: "modal:test", Script: "start()",
		X: 1, Y: 2, Width: 30, Height: 40, Hidden: true, Transparent: true})
	if err != nil || got != view {
		t.Fatalf("the creation answered %p, %v", got, err)
	}
	want := []any{uintptr(9), uint64(4), "modal:test", "start()", 1.0, 2.0, 30.0, 40.0, true, true}
	if !reflect.DeepEqual(asked, want) {
		t.Fatalf("the library was asked %v, want %v", asked, want)
	}
}

// The commits, the messages and the end of the web process of a native web view reach the receivers of the last creation.
// contract: platform.linux.native-web-view-callbacks-reach-the-last-creation
func TestTheCallbacksOfANativeWebViewReachTheReceiversOfTheLastCreation(t *testing.T) {
	saved := nativeWebviewCreate
	t.Cleanup(func() { nativeWebviewCreate = saved })
	nativeWebviewCreate = func(uintptr, uint64, string, string, float64, float64, float64, float64, bool, bool) unsafe.Pointer {
		return unsafe.Pointer(new(byte))
	}
	events := make(chan string, 3)
	_, err := (implementation{}).CreateWebview(1, platform.WebviewOptions{Identifier: 7,
		Committed:  func(identifier uint64, url string) { events <- fmt.Sprintf("commit %d %s", identifier, url) },
		Receive:    func(identifier uint64, body string) { events <- fmt.Sprintf("message %d %s", identifier, body) },
		Terminated: func(identifier uint64) { events <- fmt.Sprintf("ended %d", identifier) },
	})
	if err != nil {
		t.Fatal(err)
	}
	nativeCommitted(7, text("app://host/modal.html"))
	nativeMessage(7, text("hello"))
	nativeTerminated(7)
	got := map[string]bool{}
	for range 3 {
		got[<-events] = true
	}
	for _, want := range []string{"commit 7 app://host/modal.html", "message 7 hello", "ended 7"} {
		if !got[want] {
			t.Fatalf("the receivers got %v, without %q", got, want)
		}
	}
}

// The keyboard move of a modal gives the library 1 to take the keyboard and 0 to return it.
// contract: platform.linux.modal-keyboard-move-gives-one-or-zero
func TestTheKeyboardMoveOfAModalGivesTheLibraryOneOrZero(t *testing.T) {
	saved := modalViewFocus
	t.Cleanup(func() { modalViewFocus = saved })
	var asked []int32
	modalViewFocus = func(_ unsafe.Pointer, take int32) { asked = append(asked, take) }
	view := unsafe.Pointer(new(byte))
	(implementation{}).FocusModal(view, true)
	(implementation{}).FocusModal(view, false)
	if !reflect.DeepEqual(asked, []int32{1, 0}) {
		t.Fatalf("the library was asked %v, want [1 0]", asked)
	}
}

// A collection request that the library refuses is an error of the host, and one that the library sends is no error.
// contract: platform.linux.refused-collection-request-is-an-error
func TestACollectionRequestThatTheLibraryRefusesIsAnError(t *testing.T) {
	saved := mainSpWebviewCollectGarbage
	t.Cleanup(func() { mainSpWebviewCollectGarbage = saved })
	view := unsafe.Pointer(new(byte))
	var asked unsafe.Pointer
	mainSpWebviewCollectGarbage = func(given unsafe.Pointer) bool { asked = given; return false }
	if err := (implementation{}).CollectGarbage(view); err == nil {
		t.Fatal("a refused collection request answered no error")
	}
	if asked != view {
		t.Fatalf("the library was asked for %p, want %p", asked, view)
	}
	mainSpWebviewCollectGarbage = func(unsafe.Pointer) bool { return true }
	if err := (implementation{}).CollectGarbage(view); err != nil {
		t.Fatalf("a sent collection request answered %v", err)
	}
}

// The end of the web process of a web view is delivered to the receiver of its observation with the reason, the end of the
// observation deletes the receiver, and a view that the library refuses is an error that keeps no receiver.
// contract: platform.linux.web-process-end-is-delivered-to-its-receiver
func TestTheEndOfTheWebProcessOfAWebViewIsDeliveredToItsReceiver(t *testing.T) {
	saved := mainSpWebviewObserveProcessEnd
	t.Cleanup(func() { mainSpWebviewObserveProcessEnd = saved })
	view := unsafe.Pointer(new(byte))
	var asked, ended, release, context uintptr
	mainSpWebviewObserveProcessEnd = func(given, endedCallback, releaseCallback, receiver uintptr) bool {
		asked, ended, release, context = given, endedCallback, releaseCallback, receiver
		return true
	}
	var reasons []string
	if err := ObserveWebviewProcessEnd(view, func(reason string) { reasons = append(reasons, reason) }); err != nil {
		t.Fatal(err)
	}
	if asked != uintptr(view) {
		t.Fatalf("the library was asked for %#x, want %p", asked, view)
	}
	reason := []byte("terminated by the API\x00")
	purego.SyscallN(ended, context, uintptr(unsafe.Pointer(&reason[0])))
	if !reflect.DeepEqual(reasons, []string{"terminated by the API"}) {
		t.Fatalf("the receiver got %q, want the reason of the end", reasons)
	}
	purego.SyscallN(release, context)
	if live(context) {
		t.Fatal("the receiver of a released observation is still live")
	}
	mainSpWebviewObserveProcessEnd = func(_, _, _, receiver uintptr) bool { context = receiver; return false }
	if err := ObserveWebviewProcessEnd(view, func(string) {}); err == nil {
		t.Fatal("a refused observation answered no error")
	}
	if live(context) {
		t.Fatal("the receiver of a refused observation is still live")
	}
}

// The end of the page process of a window is observed on the main web view of the window: the observation registers the main web
// view, of which the framework adapters of the Go host give no handle, observes that web view and gives each reason to its
// receiver; a window without a main web view is an error that starts no observation.
// contract: platform.linux.page-process-end-is-observed-on-the-main-web-view
func TestTheEndOfThePageProcessOfAWindowIsObservedOnItsMainWebView(t *testing.T) {
	savedRegister, savedMain, savedObserve := nativeWindowSetMainWebview, mainSpWindowMainWebview, mainSpWebviewObserveProcessEnd
	t.Cleanup(func() {
		nativeWindowSetMainWebview, mainSpWindowMainWebview, mainSpWebviewObserveProcessEnd = savedRegister, savedMain, savedObserve
	})
	main := unsafe.Pointer(new(byte))
	var registered, observed, ended, release, context uintptr
	nativeWindowSetMainWebview = func(window uintptr) *byte { registered = window; return nil }
	mainSpWindowMainWebview = func(uintptr) unsafe.Pointer { return main }
	mainSpWebviewObserveProcessEnd = func(view, endedCallback, releaseCallback, receiver uintptr) bool {
		observed, ended, release, context = view, endedCallback, releaseCallback, receiver
		return true
	}
	var reasons []string
	if err := ObserveMainPageEnd(7, func(reason string) { reasons = append(reasons, reason) }); err != nil {
		t.Fatal(err)
	}
	if registered != 7 {
		t.Fatalf("the main web view of window %d was registered, want window 7", registered)
	}
	if observed != uintptr(main) {
		t.Fatalf("the observation is on %#x, want the main web view %p", observed, main)
	}
	reason := []byte("crashed\x00")
	purego.SyscallN(ended, context, uintptr(unsafe.Pointer(&reason[0])))
	purego.SyscallN(release, context)
	if !reflect.DeepEqual(reasons, []string{"crashed"}) {
		t.Fatalf("the receiver got %q, want the reason of the end", reasons)
	}
	observed = 0
	mainSpWindowMainWebview = func(uintptr) unsafe.Pointer { return nil }
	if err := ObserveMainPageEnd(7, func(string) {}); err == nil {
		t.Fatal("a window without a main web view answered no error")
	}
	if observed != 0 {
		t.Fatal("a window without a main web view started an observation")
	}
}
