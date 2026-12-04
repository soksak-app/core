//go:build windows

package windows

import (
	"runtime"
	"testing"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

const wsOverlappedWindow = 0x00CF0000

var (
	procDestroyWindow         = user32.NewProc("DestroyWindow")
	procDwmGetWindowAttribute = dwmapi.NewProc("DwmGetWindowAttribute")
)

// testWindow creates a hidden top-level window on the thread of the test, which it locks until the end of the test, when the window is
// destroyed: a window belongs to the thread that created it.
func testWindow(t *testing.T) uintptr {
	t.Helper()
	runtime.LockOSThread()
	// The system registers the class STATIC for every process, so the test registers no class of its own.
	class, _ := sys.UTF16PtrFromString("STATIC")
	title, _ := sys.UTF16PtrFromString("soksak test window")
	window, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), uintptr(unsafe.Pointer(title)), wsOverlappedWindow,
		0, 0, 640, 480, 0, 0, 0, 0)
	if window == 0 {
		runtime.UnlockOSThread()
		t.Fatalf("the test window was not created: %v", err)
	}
	t.Cleanup(func() {
		destroyTestWindow(t, window)
		runtime.UnlockOSThread()
	})
	return window
}

// destroyTestWindow destroys a test window that still exists.
func destroyTestWindow(t *testing.T, window uintptr) {
	t.Helper()
	if exists, _, _ := procIsWindow.Call(window); exists == 0 {
		return
	}
	if destroyed, _, err := procDestroyWindow.Call(window); destroyed == 0 {
		t.Errorf("the test window was not destroyed: %v", err)
	}
}

// windowAttribute reads a 32-bit attribute of the desktop window manager of window.
func windowAttribute(t *testing.T, window uintptr, attribute uint32) int32 {
	t.Helper()
	var value int32
	if result, _, _ := procDwmGetWindowAttribute.Call(window, uintptr(attribute), uintptr(unsafe.Pointer(&value)), unsafe.Sizeof(value)); failedResult(result) {
		t.Fatal(resultError("DwmGetWindowAttribute", result))
	}
	return value
}

// contract: platform.windows.window.resize-animation-needs-no-process-setting
func TestTheInstantResizeChangesNothingForTheProcess(t *testing.T) {
	if err := (implementation{}).InstantWindowResize(); err != nil {
		t.Fatal(err)
	}
}

// contract: platform.windows.webview.main-window-follows-the-appearance
func TestTheCaptionFollowsTheAppearance(t *testing.T) {
	window := testWindow(t)
	for _, dark := range []bool{true, false} {
		if err := setDarkCaption(window, dark); err != nil {
			t.Fatal(err)
		}
		want := int32(0)
		if dark {
			want = 1
		}
		if got := windowAttribute(t, window, dwmwaUseImmersiveDarkMode); got != want {
			t.Fatalf("dark caption %d, want %d", got, want)
		}
	}
}

// contract: platform.windows.webview.main-window-follows-the-appearance
func TestTheCaptionOfAGoneWindowIsAnError(t *testing.T) {
	window := testWindow(t)
	destroyTestWindow(t, window)
	if err := setDarkCaption(window, true); err == nil {
		t.Fatal("the caption of a destroyed window was set")
	}
}
