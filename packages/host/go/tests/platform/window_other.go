//go:build !darwin && !linux

package platform

import (
	"fmt"
	"runtime"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The native test windows of the tests of a package. The native library of this operating system has no native test interface, so
// each function fails the test with that reason.

func Window(t testing.TB, _ func(func()), _, _ float64) platform.Window {
	t.Helper()
	t.Fatal(windowsNotImplemented())
	return 0
}

func TitledWindow(t testing.TB, _ func(func()), _, _ float64) platform.Window {
	t.Helper()
	t.Fatal(windowsNotImplemented())
	return 0
}

func UnshownWindow(t testing.TB, _ func(func()), _, _ float64) platform.Window {
	t.Helper()
	t.Fatal(windowsNotImplemented())
	return 0
}

func WindowWithMainPage(t testing.TB, _ func(func()), _, _ float64, _ string) platform.Window {
	t.Helper()
	t.Fatal(windowsNotImplemented())
	return 0
}

func TitledWindowWithMainPage(t testing.TB, _ func(func()), _, _ float64, _ string) platform.Window {
	t.Helper()
	t.Fatal(windowsNotImplemented())
	return 0
}

func ReleaseHeldPresentations(t testing.TB) {
	t.Helper()
	t.Fatal(windowsNotImplemented())
}

func ImageRegions(t testing.TB, _ func(func()), _ platform.Window) uint64 {
	t.Helper()
	t.Fatal(windowsNotImplemented())
	return 0
}

func KeysWait(t testing.TB, _ func(func()), _ platform.Window) (waiting, decision, modal bool) {
	t.Helper()
	t.Fatal(windowsNotImplemented())
	return false, false, false
}

func PresentLeaseFrame(t testing.TB, _ func(func()), _ unsafe.Pointer, _, _ uint64, _ int32) {
	t.Helper()
	t.Fatal(windowsNotImplemented())
}

func TitlebarInPage(t testing.TB) bool {
	t.Helper()
	t.Fatal(windowsNotImplemented())
	return false
}

// NoMainWebViewCause is empty: this operating system has no native library that registers a main web view.
const NoMainWebViewCause = ""

func EndDocumentStore(string) error { return windowsNotImplemented() }

// EndNativeTest has nothing to end: no function of the facade starts a window or a process on this system.
func EndNativeTest(func(func())) error { return nil }

func DocumentStoreIsOpen(string) (bool, error) { return false, windowsNotImplemented() }

func windowsNotImplemented() error {
	return fmt.Errorf("the native test interface is not implemented on %s", runtime.GOOS)
}
