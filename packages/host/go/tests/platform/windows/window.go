//go:build windows

// Package windows is the native test interface of the Go host tests on Windows (docs/spec/hosts.md#windows-state). Windows has no
// native library, so the interface creates its test windows through the Windows API and reads the state that the tests read from the
// Windows platform. Each function states the contract of the function of the same name of the darwin facade
// (tests/platform/darwin/window.go).
package windows

import (
	"errors"
	"fmt"
	"math"
	"sync"
	"syscall"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	windowsplatform "github.com/soksak-app/core/packages/host/go/src/platform/windows"
	sys "golang.org/x/sys/windows"
)

var (
	user32   = sys.NewLazySystemDLL("user32.dll")
	kernel32 = sys.NewLazySystemDLL("kernel32.dll")

	procRegisterClassExW         = user32.NewProc("RegisterClassExW")
	procCreateWindowExW          = user32.NewProc("CreateWindowExW")
	procDestroyWindow            = user32.NewProc("DestroyWindow")
	procDefWindowProcW           = user32.NewProc("DefWindowProcW")
	procIsWindow                 = user32.NewProc("IsWindow")
	procSetWindowPos             = user32.NewProc("SetWindowPos")
	procGetDpiForWindow          = user32.NewProc("GetDpiForWindow")
	procAdjustWindowRectExForDpi = user32.NewProc("AdjustWindowRectExForDpi")
	procGetSystemMetrics         = user32.NewProc("GetSystemMetrics")
	procEnumChildWindows         = user32.NewProc("EnumChildWindows")
	procGetClassNameW            = user32.NewProc("GetClassNameW")
	procGetClientRect            = user32.NewProc("GetClientRect")
	procGetModuleHandleW         = kernel32.NewProc("GetModuleHandleW")
	procRtlMoveMemory            = kernel32.NewProc("RtlMoveMemory")
)

// The values of the windows of the interface (winuser.h).
const (
	wsPopup            = 0x80000000
	wsOverlappedWindow = 0x00CF0000
	wsClipChildren     = 0x02000000
	swpNoZOrder        = 0x0004
	swpNoActivate      = 0x0010
	swpShowWindow      = 0x0040
	smXVirtualScreen   = 76
	smCxVirtualScreen  = 78
	smYVirtualScreen   = 77
	wmSize             = 0x0005
	// testWindowClass is the class of the test windows, whose window procedure is testWindowProc.
	testWindowClass = "soksak-test-window"
	// imageRegionClass is the class of the views of the image regions of the platform (docs/spec/native-surfaces.md#image-regions-on-windows).
	imageRegionClass = "soksak-image-region"
)

// windowClassEx is WNDCLASSEXW.
type windowClassEx struct {
	size, style                        uint32
	proc                               uintptr
	classExtra, windowExtra            int32
	instance, icon, cursor, background uintptr
	menuName, className                *uint16
	iconSmall                          uintptr
}

// rect is RECT.
type rect struct{ left, top, right, bottom int32 }

// registerTestWindowClass registers the class of the test windows once.
var registerTestWindowClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(testWindowClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("the module of the test windows: %w", err)
	}
	class := windowClassEx{proc: syscall.NewCallback(testWindowProc), instance: instance, className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("the class %s: %w", testWindowClass, err)
	}
	return nil
})

// testWindowProc is the window procedure of the test windows: the main page of a window follows the size of its client area, as the
// web view of a framework does, and every message goes on to DefWindowProcW.
func testWindowProc(window, message, wParam, lParam uintptr) uintptr {
	if message == wmSize {
		resize(window)
	}
	// DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// Window creates a borderless popup window with a client area of the given size in points at the scale of the window, shown without
// activation where no part of it lies on a display, and destroys it when the test ends. The windows of the platform belong to its UI
// thread, which the main thread of the test process runs (testplatform.InstallMainThread), so onMain is the function of the test that
// runs a task on the main thread and returns when it returned; creation and the destruction at the end of the test run through it.
// The returned handle is the HWND, the platform.Window of the Windows layer.
func Window(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return window(t, onMain, width, height, wsPopup|wsClipChildren, true)
}

// TitledWindow creates the window of Window as an overlapped window with a caption and a sizing frame, as a framework creates its
// window, so the operations of the platform on the title bar and the window controls run on it. The window has no main web view.
func TitledWindow(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return window(t, onMain, width, height, wsOverlappedWindow|wsClipChildren, true)
}

// UnshownWindow creates the window of Window that nothing shows, so it is not visible and an operation that needs a shown window
// refuses it.
func UnshownWindow(t testing.TB, onMain func(func()), width, height float64) platform.Window {
	t.Helper()
	return window(t, onMain, width, height, wsPopup|wsClipChildren, false)
}

func window(t testing.TB, onMain func(func()), width, height float64, style uintptr, shown bool) platform.Window {
	t.Helper()
	var handle uintptr
	var err error
	onMain(func() { handle, err = createWindow(width, height, style, shown) })
	if err != nil {
		t.Fatalf("the native test window of size %gx%g was not created: %v", width, height, err)
	}
	t.Cleanup(func() {
		var err error
		onMain(func() { err = destroyWindow(handle) })
		if err != nil {
			t.Errorf("the native test window was not closed: %v", err)
		}
	})
	return platform.Window(handle)
}

// createWindow creates a test window of the style on the calling thread, which is the main thread.
func createWindow(width, height float64, style uintptr, shown bool) (uintptr, error) {
	if math.IsNaN(width) || math.IsInf(width, 0) || width <= 0 || math.IsNaN(height) || math.IsInf(height, 0) || height <= 0 {
		return 0, errors.New("the size of a test window must be positive and finite")
	}
	if err := registerTestWindowClass(); err != nil {
		return 0, err
	}
	class, err := sys.UTF16PtrFromString(testWindowClass)
	if err != nil {
		return 0, err
	}
	title, err := sys.UTF16PtrFromString("soksak native test window")
	if err != nil {
		return 0, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return 0, fmt.Errorf("the module of the test windows: %w", err)
	}
	// The window starts to the right of the virtual screen, the bounding rectangle of every display, so no part of it lies on a
	// display.
	// default: GetSystemMetrics answers 0 for an unknown index and sets no error; these indices exist on every Windows.
	left, _, _ := procGetSystemMetrics.Call(smXVirtualScreen)
	span, _, _ := procGetSystemMetrics.Call(smCxVirtualScreen)
	top, _, _ := procGetSystemMetrics.Call(smYVirtualScreen)
	x, y := int32(left)+int32(span)+100, int32(top)
	created, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), uintptr(unsafe.Pointer(title)), style,
		uintptr(x), uintptr(y), 1, 1, 0, 0, instance, 0)
	if created == 0 {
		return 0, fmt.Errorf("CreateWindowExW: %w", err)
	}
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error; the window was just created.
	dpi, _, _ := procGetDpiForWindow.Call(created)
	if dpi == 0 {
		return 0, errors.Join(fmt.Errorf("the window %#x has no DPI", created), destroyWindow(created))
	}
	scale := float64(dpi) / 96
	frame := rect{right: int32(math.Round(width * scale)), bottom: int32(math.Round(height * scale))}
	if adjusted, _, err := procAdjustWindowRectExForDpi.Call(uintptr(unsafe.Pointer(&frame)), style, 0, 0, dpi); adjusted == 0 {
		return 0, errors.Join(fmt.Errorf("AdjustWindowRectExForDpi: %w", err), destroyWindow(created))
	}
	flags := uintptr(swpNoZOrder | swpNoActivate)
	if shown {
		flags |= swpShowWindow
	}
	if placed, _, err := procSetWindowPos.Call(created, 0, uintptr(x), uintptr(y), uintptr(frame.right-frame.left),
		uintptr(frame.bottom-frame.top), flags); placed == 0 {
		return 0, errors.Join(fmt.Errorf("SetWindowPos: %w", err), destroyWindow(created))
	}
	return created, nil
}

// destroyWindow destroys a test window on the calling thread, which created it. A window that a test destroyed already, such as a
// test of the close of a window, is gone and needs nothing.
func destroyWindow(window uintptr) error {
	// default: IsWindow answers whether the handle names a window and sets no error.
	if exists, _, _ := procIsWindow.Call(window); exists == 0 {
		return nil
	}
	if destroyed, _, err := procDestroyWindow.Call(window); destroyed == 0 {
		return fmt.Errorf("DestroyWindow %#x: %w", window, err)
	}
	return nil
}

// WindowWithMainPage creates the window of Window and gives it the main web view that a framework gives its window: a WebView2 that
// fills the client area and has loaded the page fixture of tests/platform/windows/fixtures, named by its file name, registered as the
// main web view of the window (main_page.go). The web view closes before the window at the end of the test.
func WindowWithMainPage(t testing.TB, onMain func(func()), width, height float64, fixture string) platform.Window {
	t.Helper()
	return mainPage(t, onMain, Window(t, onMain, width, height), fixture)
}

// TitledWindowWithMainPage is WindowWithMainPage on the window of TitledWindow.
func TitledWindowWithMainPage(t testing.TB, onMain func(func()), width, height float64, fixture string) platform.Window {
	t.Helper()
	return mainPage(t, onMain, TitledWindow(t, onMain, width, height), fixture)
}

// ReleaseHeldPresentations releases the presentation waits that the fault point SOKSAK_FAULT_VIEW_PRESENTATION=hold of the platform
// holds (docs/spec/native-surfaces.md#native-web-views-on-windows), as the darwin facade releases those of the native library.
func ReleaseHeldPresentations(t testing.TB) {
	t.Helper()
	windowsplatform.ReleaseHeldPresentations()
}

// ImageRegions returns the number of image region views that the window holds: the windows of the class of the image regions under
// it, read on the main thread.
func ImageRegions(t testing.TB, onMain func(func()), window platform.Window) uint64 {
	t.Helper()
	var count uint64
	var err error
	onMain(func() { count, err = imageRegions(uintptr(window)) })
	if err != nil {
		t.Fatalf("the image regions of the window were not read: %v", err)
	}
	return count
}

// regionCount is the count of the enumeration of imageRegions, which runs on the main thread alone.
var regionCount struct {
	count uint64
	err   error
}

// countRegion is the callback of EnumChildWindows of imageRegions: it counts each window of the class of the image regions.
var countRegion = sync.OnceValue(func() uintptr {
	return syscall.NewCallback(func(window, _ uintptr) uintptr {
		name := make([]uint16, len(imageRegionClass)+2)
		length, _, err := procGetClassNameW.Call(window, uintptr(unsafe.Pointer(&name[0])), uintptr(len(name)))
		if length == 0 {
			regionCount.err = fmt.Errorf("the class of the window %#x: %w", window, err)
			return 0
		}
		if sys.UTF16ToString(name[:length]) == imageRegionClass {
			regionCount.count++
		}
		return 1
	})
})

func imageRegions(window uintptr) (uint64, error) {
	// default: IsWindow answers whether the handle names a window and sets no error.
	if exists, _, _ := procIsWindow.Call(window); exists == 0 {
		return 0, fmt.Errorf("the handle %#x names no window", window)
	}
	regionCount.count, regionCount.err = 0, nil
	// default: the result of EnumChildWindows is not used, and the callback records its own failure.
	procEnumChildWindows.Call(window, countRegion(), 0)
	return regionCount.count, regionCount.err
}

// KeysWait returns the key wait of the window: whether its keys wait, whether they wait for the decision of the workbench and whether
// they wait for a modal, read from the platform on the main thread.
func KeysWait(t testing.TB, onMain func(func()), window platform.Window) (waiting, decision, modal bool) {
	t.Helper()
	var err error
	onMain(func() { waiting, decision, modal, err = windowsplatform.KeysWaitState(window) })
	if err != nil {
		t.Fatalf("the key wait of the window was not read: %v", err)
	}
	return waiting, decision, modal
}

// PresentLeaseFrame fails the test: the platform of Windows presents no image into an image region.
func PresentLeaseFrame(t testing.TB, _ func(func()), _ unsafe.Pointer, _, _ uint64, _ int32) {
	t.Helper()
	t.Fatal("the frame of a lease image region is not implemented on windows: the platform presents no image")
}

// EndNativeTest ends what the native test interface started, so the test process leaves no process behind when it exits: it runs
// once after the tests, when every window of the interface is closed, and onMain runs the release on the main thread. The WebView2
// environment of the main pages ends, the wait lasts until its browser process ended, and its user data folder is removed.
func EndNativeTest(onMain func(func())) error { return endWebview2(onMain) }

// EndDocumentStore ends the data store of the documents of directory, the WebView2 environment of its regions, through the platform and
// returns when the browser process of the store ended, so no process of WebView2 writes into the directory afterward and its folder can
// be removed. Every document of the directory must be closed first. The end runs on the UI thread, the main thread, which the test
// runs, and waits for the end of a process, so EndDocumentStore runs on a goroutine of the test and never on the main thread. It
// returns the refusal of the end (docs/spec/hosts.md#windows-state).
func EndDocumentStore(directory string) error { return windowsplatform.EndDocumentStore(directory) }

// DocumentStoreIsOpen reports whether the platform holds the data store of the documents of directory, an ending store included. A
// directory without a store, such as a folder of the user data folder of WebView2, reports false. The query runs on the main thread,
// so DocumentStoreIsOpen runs on a goroutine of the test and never on the main thread.
func DocumentStoreIsOpen(directory string) (bool, error) {
	return windowsplatform.DocumentStoreIsOpen(directory)
}
