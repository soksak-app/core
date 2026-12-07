//go:build darwin

package darwin

// The web views, the surface hosts and the file drop of the Go module against the answers of the native library. The library makes
// and changes them on the main thread, which a test of this package does not run, so the test replaces the bound functions with
// ones that record their calls and answer as the library answers, in texts that the library allocates, which the module frees.

import (
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A window without a window composition makes no surface host and answers an error, and a window with its composition makes
// surface hosts and receives file drops until the library releases the receiver.
// contract: platform.darwin.surfaces-need-a-window-composition
func TestSurfacesNeedAWindowComposition(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	composed := platform.Window(3)
	native.MainSpSurfaceCreate = func(window uintptr) unsafe.Pointer {
		if platform.Window(window) != composed {
			return nil
		}
		return unsafe.Pointer(new(byte))
	}
	var receiver uintptr
	native.WindowFileDrop = func(main unsafe.Pointer, context uintptr) bool {
		receiver = context
		return main != nil
	}
	host := implementation{}
	if _, err := host.CreateSurface(platform.Window(4)); err == nil || err.Error() != "cannot create SurfaceHost" {
		t.Errorf("a window without a composition answered %v", err)
	}
	if surface, err := host.CreateSurface(composed); surface == nil || err != nil {
		t.Errorf("a window with its composition answered %v and %v", surface, err)
	}
	if err := host.FileDrop(nil, func(string) {}); err == nil || err.Error() != "the main webview has no window composition for file drops" {
		t.Errorf("a file drop without a composition answered %v", err)
	}
	var dropped []string
	if err := host.FileDrop(unsafe.Pointer(new(byte)), func(json string) { dropped = append(dropped, json) }); err != nil {
		t.Fatalf("a file drop of a composition answered %v", err)
	}
	files := native.CString(`["/a"]`)
	goHost_file_dropped(receiver, files)
	native.Free(unsafe.Pointer(files))
	goHost_file_drop_released(receiver)
	if !reflect.DeepEqual(dropped, []string{`["/a"]`}) {
		t.Errorf("the receiver received %q", dropped)
	}
}

// The module answers the refusals of the library for the main web view, its appearance and the garbage collection, and frees the
// text of a refused registration.
// contract: platform.darwin.main-webview-answers-the-library
func TestTheMainWebviewAnswersTheLibrary(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	refusal := ""
	native.NativeWindowSetMainWebview = func(uintptr) *byte {
		if refusal == "" {
			return nil
		}
		return native.CString(refusal)
	}
	native.MainSpWindowMainWebview = func(uintptr) unsafe.Pointer { return nil }
	native.NativeWindowConfigureMain = func(uintptr, bool) bool { return false }
	native.MainSpWebviewCollectGarbage = func(unsafe.Pointer) bool { return false }
	host := implementation{}
	if err := host.SetMainWebview(platform.Window(1)); err != nil {
		t.Errorf("an accepted registration answered %v", err)
	}
	refusal = "the window has no web view"
	if err := host.SetMainWebview(platform.Window(1)); err == nil || err.Error() != "the main web view was not registered: the window has no web view" {
		t.Errorf("a refused registration answered %v", err)
	}
	if _, err := host.MainWebview(platform.Window(1)); err == nil || err.Error() != "the window has no registered app DOM webview" {
		t.Errorf("a window without a main web view answered %v", err)
	}
	if err := host.ConfigureMainWindow(platform.Window(1), true); err == nil ||
		err.Error() != "the window has no main webview or the requested appearance is unavailable" {
		t.Errorf("a refused appearance answered %v", err)
	}
	if err := host.CollectGarbage(unsafe.Pointer(new(byte))); err == nil || err.Error() != "the JavaScript garbage collection request is unavailable" {
		t.Errorf("a refused collection answered %v", err)
	}
}

// The window overlays reach the library as the visible rectangles, five values each, and a missing window is refused.
// contract: platform.darwin.window-overlays-go-to-the-library
func TestTheWindowOverlaysReachTheLibrary(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	var received []float64
	native.MainSpSurfaceSetWindowOverlays = func(_ uintptr, data *float64, count uint64) {
		received = nil
		if count > 0 {
			received = append(received, unsafe.Slice(data, count*5)...)
		}
	}
	host := implementation{}
	overlays := []platform.WindowOverlay{
		{X: 1, Y: 2, W: 3, H: 4, Visible: true, Cut: true},
		{X: 6, Y: 7, W: 8, H: 9, Visible: false},
	}
	if err := host.SetWindowOverlays(platform.Window(1), overlays); err != nil {
		t.Fatal(err)
	}
	want := make([]float64, 0)
	for _, value := range platform.VisibleWindowOverlayRects(overlays) {
		want = append(want, float64(value))
	}
	if !reflect.DeepEqual(received, want) || len(want) != 5 {
		t.Errorf("the library received %v, want the visible rectangle %v", received, want)
	}
	if err := host.SetWindowOverlays(0, overlays); err == nil || err.Error() != "cannot set window overlays without a window" {
		t.Errorf("a missing window answered %v", err)
	}
}
