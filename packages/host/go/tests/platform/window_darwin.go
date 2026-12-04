//go:build darwin

package platform

import (
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/platform/darwin"
)

// The native test windows of the tests of a package: each function is the function of the same name of the native test interface of
// the operating system, which states its contract (tests/platform/darwin/window.go).

func Window(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return darwin.Window(t, onMain, width, height)
}

func TitledWindow(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return darwin.TitledWindow(t, onMain, width, height)
}

// UnshownWindow is the window of Window, which nothing orders on screen, so it is not visible.
func UnshownWindow(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return darwin.Window(t, onMain, width, height)
}

func WindowWithMainPage(t testing.TB, onMain func(func()), width, height float64, fixture string) platform.Window {
	t.Helper()
	return darwin.WindowWithMainPage(t, onMain, width, height, fixture)
}

func TitledWindowWithMainPage(t testing.TB, onMain func(func()), width, height float64, fixture string) platform.Window {
	t.Helper()
	return darwin.TitledWindowWithMainPage(t, onMain, width, height, fixture)
}

// TitlebarInPage reports whether the title bar and the window buttons of a window lie in its page (docs/spec/hosts.md). They do on
// macOS: the title bar height of a titled window is the height that was set, and its window controls are the region of the standard
// window buttons.
func TitlebarInPage(testing.TB) bool { return true }

// NoMainWebViewCause is the cause that the native library gives when the registration of the main web view finds no web view in the
// content view of the window (docs/spec/host-contract.md, application.window.main-web-view-failure-names-its-cause).
const NoMainWebViewCause = "the window holds no main web view in its content view"

func ReleaseHeldPresentations(t testing.TB) {
	t.Helper()
	darwin.ReleaseHeldPresentations(t)
}

func ImageRegions(t testing.TB, onMain func(func()), window platform.Window) uint64 {
	t.Helper()
	return darwin.ImageRegions(t, onMain, window)
}

func KeysWait(t testing.TB, onMain func(func()), window platform.Window) (waiting, decision, modal bool) {
	t.Helper()
	return darwin.KeysWait(t, onMain, window)
}

func PresentLeaseFrame(t testing.TB, onMain func(func()), region unsafe.Pointer, generation, raster uint64, sequence int32) {
	t.Helper()
	darwin.PresentLeaseFrame(t, onMain, region, generation, raster, sequence)
}

func EndNativeTest(onMain func(func())) error { return darwin.EndNativeTest(onMain) }

func EndDocumentStore(directory string) error { return darwin.EndDocumentStore(directory) }

func DocumentStoreIsOpen(directory string) (bool, error) {
	return darwin.DocumentStoreIsOpen(directory)
}
