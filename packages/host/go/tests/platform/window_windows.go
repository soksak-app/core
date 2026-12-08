//go:build windows

package platform

import (
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/platform/windows"
)

// The native test windows of the tests of a package: each function is the function of the same name of the native test interface of
// Windows, which states its contract (tests/platform/windows/window.go).

func Window(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return windows.Window(t, onMain, width, height)
}

func TitledWindow(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return windows.TitledWindow(t, onMain, width, height)
}

func UnshownWindow(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return windows.UnshownWindow(t, onMain, width, height)
}

func WindowWithMainPage(t testing.TB, onMain func(func()), width, height float64, fixture string) platform.Window {
	t.Helper()
	return windows.WindowWithMainPage(t, onMain, width, height, fixture)
}

func TitledWindowWithMainPage(t testing.TB, onMain func(func()), width, height float64, fixture string) platform.Window {
	t.Helper()
	return windows.TitledWindowWithMainPage(t, onMain, width, height, fixture)
}

// TitlebarInPage reports whether the title bar and the window buttons of a window lie in its page (docs/spec/hosts.md). They do on
// Windows: the page draws the title bar, whose height is the height that was set, and the platform draws the window buttons over its
// right end, which are the window controls (docs/spec/hosts.md#window-buttons).
func TitlebarInPage(testing.TB) bool { return true }

// NoMainWebViewCause is the cause that the platform gives when the registration of the main web view finds no web view that the
// framework set for the window (docs/spec/host-contract.md, application.window.main-web-view-failure-names-its-cause).
const NoMainWebViewCause = "the framework set no web view of the window"

func ReleaseHeldPresentations(t testing.TB) {
	t.Helper()
	windows.ReleaseHeldPresentations(t)
}

func ImageRegions(t testing.TB, onMain func(func()), window platform.Window) uint64 {
	t.Helper()
	return windows.ImageRegions(t, onMain, window)
}

func KeysWait(t testing.TB, onMain func(func()), window platform.Window) (waiting, decision, modal bool) {
	t.Helper()
	return windows.KeysWait(t, onMain, window)
}

func PresentLeaseFrame(t testing.TB, onMain func(func()), region unsafe.Pointer, generation, raster uint64, sequence int32) {
	t.Helper()
	windows.PresentLeaseFrame(t, onMain, region, generation, raster, sequence)
}

func EndNativeTest(onMain func(func())) error { return windows.EndNativeTest(onMain) }

func EndDocumentStore(directory string) error { return windows.EndDocumentStore(directory) }

func DocumentStoreIsOpen(directory string) (bool, error) {
	return windows.DocumentStoreIsOpen(directory)
}
