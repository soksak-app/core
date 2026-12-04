//go:build windows

package windows

import (
	"fmt"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// registerTestWebview enters a web view of window into the registry as SetWebview does, without the COM objects that only the
// calls of the web view read, and removes it at the end of the test.
func registerTestWebview(t *testing.T, window uintptr, controller unsafe.Pointer) {
	t.Helper()
	webviewsMu.Lock()
	webviews[window] = &nativeWebview{window: window, controllerPointer: controller}
	webviewsMu.Unlock()
	t.Cleanup(func() {
		webviewsMu.Lock()
		delete(webviews, window)
		webviewsMu.Unlock()
	})
}

// contract: platform.windows.webview.main-web-view-takes-its-window
func TestTheMainWebViewIsTheWebViewThatTheFrameworkSet(t *testing.T) {
	var controller byte
	window := uintptr(0x7001)
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	if err := (implementation{}).SetMainWebview(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	// The registration of the same web view again changes nothing.
	if err := (implementation{}).SetMainWebview(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	main, err := (implementation{}).MainWebview(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	if main != unsafe.Pointer(&controller) {
		t.Fatalf("main web view %p, want the controller %p", main, &controller)
	}
}

// contract: platform.windows.webview.main-web-view-takes-its-window
func TestAWindowWithoutAWebViewHasNoMainWebView(t *testing.T) {
	window := platform.Window(0x7002)
	want := fmt.Sprintf("the main web view was not registered: the framework set no web view of the window %#x", uintptr(window))
	if err := (implementation{}).SetMainWebview(window); err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
	if _, err := (implementation{}).MainWebview(window); err == nil || err.Error() != "the window has no registered main web view" {
		t.Fatalf("error %v, want the missing main web view", err)
	}
	if err := (implementation{}).ConfigureMainWindow(window, true); err == nil || err.Error() != "the window has no registered main web view" {
		t.Fatalf("error %v, want the missing main web view", err)
	}
}

// contract: platform.windows.webview.main-web-view-takes-its-window
func TestAWebViewIsNoMainWebViewBeforeItsRegistration(t *testing.T) {
	var controller byte
	window := uintptr(0x7003)
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	if _, err := (implementation{}).MainWebview(platform.Window(window)); err == nil || err.Error() != "the window has no registered main web view" {
		t.Fatalf("error %v, want the missing main web view", err)
	}
}
