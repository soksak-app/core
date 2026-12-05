//go:build linux

package platform

import (
	"fmt"
	"sync"
	"sync/atomic"
	"testing"
	"unsafe"

	"github.com/ebitengine/purego"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The native test windows of the tests of a package on Linux: each function calls the function of the same name of the native test
// interface of Linux (packages/native/tests/platform/linux/support/host_test_api.h), and each states the contract of the function
// of the same name of the darwin facade (tests/platform/darwin/window.go). A window is a GtkWindow mapped where no part of it lies
// on the screen, except the window of UnshownWindow, which nothing showed, and its address is the platform.Window of the Linux layer.

// testLibrary is the soname of the test library of the native test interface. The dynamic loader finds it through the run path of
// the test executable, the folder of the pkg-config package soksak-linux, which holds the shared object of the library beside it
// (`make -C packages/native build-host-test`). The test library links that shared object, so its functions act on the library
// that the Linux layer loaded.
const testLibrary = "libsoksak-linux-host-test.so"

var nativeTest struct {
	once sync.Once
	err  error
	// loaded records that the test library was loaded, so that the end of the interface does not load it.
	loaded atomic.Bool

	windowCreate            func(width, height float64, window *unsafe.Pointer) *byte
	windowCreateTitled      func(width, height float64, window *unsafe.Pointer) *byte
	windowCreateUnshown     func(width, height float64, window *unsafe.Pointer) *byte
	windowClose             func(window unsafe.Pointer) *byte
	windowMainWebview       func(window uintptr, fixture *byte, webview *unsafe.Pointer) *byte
	webviewLoaded           func(webview unsafe.Pointer) *byte
	viewPresentationRelease func() *byte
	windowImageRegions      func(window uintptr, count *uint64) *byte
	windowKeysWait          func(window uintptr, waiting, decision, modal *bool) *byte
	regionPresentLease      func(region unsafe.Pointer, generation, raster uint64, sequence int32) *byte
	documentStoreClose      func(directory, refusal *byte, size uint64) *byte
	documentStoreIsOpen     func(directory *byte) bool
	end                     func() *byte
}

// nativeTestFunctions loads the test library once and binds its functions; a failure of the load is the answer of every later call.
// The Linux layer starts the shared object of the library first, because the functions of the test library run its main-thread
// functions.
func nativeTestFunctions() error {
	nativeTest.once.Do(func() {
		system, err := platform.Current()
		if err != nil {
			nativeTest.err = err
			return
		}
		if err := system.RequireMainThread(); err != nil {
			nativeTest.err = err
			return
		}
		library, err := purego.Dlopen(testLibrary, purego.RTLD_NOW|purego.RTLD_LOCAL)
		if err != nil {
			nativeTest.err = fmt.Errorf("load the native test library %s: %w", testLibrary, err)
			return
		}
		for _, each := range []struct {
			symbol   string
			function any
		}{
			{"sp_host_test_window_create", &nativeTest.windowCreate},
			{"sp_host_test_window_create_titled", &nativeTest.windowCreateTitled},
			{"sp_host_test_window_create_unshown", &nativeTest.windowCreateUnshown},
			{"sp_host_test_window_close", &nativeTest.windowClose},
			{"sp_host_test_window_main_webview", &nativeTest.windowMainWebview},
			{"sp_host_test_webview_loaded", &nativeTest.webviewLoaded},
			{"sp_host_test_view_presentation_release", &nativeTest.viewPresentationRelease},
			{"sp_host_test_window_image_regions", &nativeTest.windowImageRegions},
			{"sp_host_test_window_keys_wait", &nativeTest.windowKeysWait},
			{"sp_host_test_region_present_lease", &nativeTest.regionPresentLease},
			{"sp_host_test_document_store_close", &nativeTest.documentStoreClose},
			{"sp_host_test_document_store_is_open", &nativeTest.documentStoreIsOpen},
			{"sp_host_test_end", &nativeTest.end},
		} {
			address, err := purego.Dlsym(library, each.symbol)
			if err != nil {
				nativeTest.err = fmt.Errorf("native test symbol %s: %w", each.symbol, err)
				return
			}
			purego.RegisterFunc(each.function, address)
		}
		nativeTest.loaded.Store(true)
	})
	return nativeTest.err
}

// requireNativeTest fails the test when the test library is not loaded.
func requireNativeTest(t testing.TB) {
	t.Helper()
	if err := nativeTestFunctions(); err != nil {
		t.Fatal(err)
	}
}

// nativeTestError copies a borrowed, nullable error text of the test library.
func nativeTestError(message *byte) error {
	if message == nil {
		return nil
	}
	length := 0
	for *(*byte)(unsafe.Add(unsafe.Pointer(message), length)) != 0 {
		length++
	}
	return fmt.Errorf("native test interface: %s", string(unsafe.Slice(message, length)))
}

// TitlebarInPage reports whether the title bar and the window buttons of a window lie in its page (docs/spec/hosts.md). They do not
// on Linux: the window manager draws them in its frame outside the client window, so the title bar height of a window is 0 after
// any height was set, and its window controls are an empty region.
func TitlebarInPage(testing.TB) bool { return false }

// NoMainWebViewCause is the cause that the native library gives when the registration of the main web view finds no web view in the
// widget tree of the GtkWindow (docs/spec/host-contract.md, application.window.main-web-view-failure-names-its-cause).
const NoMainWebViewCause = "the window holds no main web view in its widget tree"

func Window(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	requireNativeTest(t)
	return window(t, onMain, width, height, nativeTest.windowCreate)
}

func TitledWindow(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	requireNativeTest(t)
	return window(t, onMain, width, height, nativeTest.windowCreateTitled)
}

func UnshownWindow(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	requireNativeTest(t)
	return window(t, onMain, width, height, nativeTest.windowCreateUnshown)
}

func window(t testing.TB, onMain func(func()), width, height float64, create func(float64, float64, *unsafe.Pointer) *byte) platform.Window {
	t.Helper()
	var handle unsafe.Pointer
	var failure *byte
	onMain(func() { failure = create(width, height, &handle) })
	if err := nativeTestError(failure); err != nil {
		t.Fatalf("the native test window of size %gx%g was not created: %v", width, height, err)
	}
	t.Cleanup(func() {
		var failure *byte
		onMain(func() { failure = nativeTest.windowClose(handle) })
		if err := nativeTestError(failure); err != nil {
			t.Errorf("the native test window was not closed: %v", err)
		}
	})
	return platform.Window(uintptr(handle))
}

func WindowWithMainPage(t testing.TB, onMain func(func()), width, height float64, fixture string) platform.Window {
	t.Helper()
	return mainPage(t, onMain, Window(t, onMain, width, height), fixture)
}

func TitledWindowWithMainPage(t testing.TB, onMain func(func()), width, height float64, fixture string) platform.Window {
	t.Helper()
	return mainPage(t, onMain, TitledWindow(t, onMain, width, height), fixture)
}

func mainPage(t testing.TB, onMain func(func()), window platform.Window, fixture string) platform.Window {
	t.Helper()
	name := append([]byte(fixture), 0)
	var view unsafe.Pointer
	var failure *byte
	onMain(func() { failure = nativeTest.windowMainWebview(uintptr(window), &name[0], &view) })
	if err := nativeTestError(failure); err != nil {
		t.Fatalf("the main web view of the native test window was not created: %v", err)
	}
	if err := nativeTestError(nativeTest.webviewLoaded(view)); err != nil {
		t.Fatalf("the main page %s of the native test window did not load: %v", fixture, err)
	}
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var registered error
	onMain(func() { registered = system.SetMainWebview(window) })
	if registered != nil {
		t.Fatalf("the main web view of the native test window was not registered: %v", registered)
	}
	return window
}

func ReleaseHeldPresentations(t testing.TB) {
	t.Helper()
	requireNativeTest(t)
	if err := nativeTestError(nativeTest.viewPresentationRelease()); err != nil {
		t.Fatalf("the held presentations were not released: %v", err)
	}
}

func ImageRegions(t testing.TB, onMain func(func()), window platform.Window) uint64 {
	t.Helper()
	requireNativeTest(t)
	var count uint64
	var failure *byte
	onMain(func() { failure = nativeTest.windowImageRegions(uintptr(window), &count) })
	if err := nativeTestError(failure); err != nil {
		t.Fatalf("the image regions of the window were not read: %v", err)
	}
	return count
}

func KeysWait(t testing.TB, onMain func(func()), window platform.Window) (waiting, decision, modal bool) {
	t.Helper()
	requireNativeTest(t)
	var failure *byte
	onMain(func() { failure = nativeTest.windowKeysWait(uintptr(window), &waiting, &decision, &modal) })
	if err := nativeTestError(failure); err != nil {
		t.Fatalf("the key wait of the window was not read: %v", err)
	}
	return waiting, decision, modal
}

func PresentLeaseFrame(t testing.TB, onMain func(func()), region unsafe.Pointer, generation, raster uint64, sequence int32) {
	t.Helper()
	requireNativeTest(t)
	var failure *byte
	onMain(func() { failure = nativeTest.regionPresentLease(region, generation, raster, sequence) })
	if err := nativeTestError(failure); err != nil {
		t.Fatalf("the frame was not presented into the region: %v", err)
	}
}

// EndNativeTest releases the web context of the main web views of the interface and returns when each child process of the test, a web
// or network process of WebKit among them, has exited. A test process that never loaded the test library started no window of it, so
// the end loads nothing then.
func EndNativeTest(onMain func(func())) error {
	if !nativeTest.loaded.Load() {
		return nil
	}
	var failure *byte
	onMain(func() { failure = nativeTest.end() })
	return nativeTestError(failure)
}

func EndDocumentStore(directory string) error {
	if err := nativeTestFunctions(); err != nil {
		return err
	}
	path := append([]byte(directory), 0)
	// The refusal is written into a buffer of this call, so ends that run at once on several goroutines each read their own.
	refusal := make([]byte, 4096)
	return nativeTestError(nativeTest.documentStoreClose(&path[0], &refusal[0], uint64(len(refusal))))
}

func DocumentStoreIsOpen(directory string) (bool, error) {
	if err := nativeTestFunctions(); err != nil {
		return false, err
	}
	path := append([]byte(directory), 0)
	return nativeTest.documentStoreIsOpen(&path[0]), nil
}
