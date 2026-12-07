//go:build darwin

package darwin

// The held dialogs and the title bar of the Go module against the answers of the native library. The library holds and answers the
// dialogs on the main thread, which a test of this package does not run, so the test replaces the bound functions with ones that
// record their calls and calls the callbacks of the library itself.

import (
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A path with a NUL byte is refused before the library, because a C text ends at its first NUL and the library would answer the
// dialog with the path cut there.
// contract: platform.darwin.dialog-answer-refuses-a-nul-path
func TestADialogAnswerWithANulPathIsRefused(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	var received [][]string
	var callback uintptr
	native.NativeDialogAnswer = func(_ uint64, list **byte, count uint64, _ bool, handle uintptr) {
		var paths []string
		for _, item := range unsafe.Slice(list, count) {
			paths = append(paths, native.GoString(item))
		}
		received = append(received, paths)
		callback = handle
	}
	var answers []string
	answered := func(failure string) { answers = append(answers, failure) }
	host := implementation{}
	host.AnswerDialog(1, []string{"/tmp/a", "/tmp/b\x00c"}, false, answered)
	host.AnswerDialog(2, []string{"/tmp/a"}, false, answered)
	goHost_native_dialog_answered(callback, nil)
	if !reflect.DeepEqual(answers, []string{"a path holds a NUL byte", ""}) {
		t.Errorf("the answers were %q", answers)
	}
	if !reflect.DeepEqual(received, [][]string{{"/tmp/a"}}) {
		t.Errorf("the library received %q, want only the answer without a NUL", received)
	}
}

// A hold of the dialogs delivers the requests of the library until its release, and a second hold is refused; the title bar answers
// the height and the refusal of the library.
// contract: platform.darwin.dialog-hold-and-titlebar-answer-the-library
func TestTheDialogHoldAndTheTitlebarAnswerTheLibrary(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	held := false
	var callback uintptr
	native.NativeWindowHoldDialogs = func(_ uintptr, handle uintptr) unsafe.Pointer {
		if held {
			return nil
		}
		held, callback = true, handle
		return unsafe.Pointer(new(byte))
	}
	native.MainSpWindowReleaseDialogs = func(unsafe.Pointer) { held = false }
	host := implementation{}
	var requests []string
	hold, err := host.HoldDialogs(platform.Window(1), func(request uint64, json string) { requests = append(requests, json) })
	if err != nil {
		t.Fatal(err)
	}
	if _, err := host.HoldDialogs(platform.Window(1), func(uint64, string) {}); err == nil || err.Error() != "the dialogs of the window are held already" {
		t.Errorf("a second hold answered %v", err)
	}
	request := native.CString(`{"kind":"open"}`)
	goHost_native_dialog_requested(callback, 4, request)
	native.Free(unsafe.Pointer(request))
	host.ReleaseDialogs(hold)
	if !reflect.DeepEqual(requests, []string{`{"kind":"open"}`}) || held || len(dialogHolds) != 0 {
		t.Errorf("the hold delivered %q and kept %v, %d holds", requests, held, len(dialogHolds))
	}

	native.MainWindowTitlebarHeight = func(window uintptr) float64 {
		if window == 0 {
			return -1
		}
		return 28
	}
	if height, err := host.TitlebarHeight(platform.Window(1)); height != 28 || err != nil {
		t.Errorf("the title bar answered %v and %v", height, err)
	}
	if _, err := host.TitlebarHeight(0); err == nil || err.Error() != "the window has no standard buttons or content view for a title bar" {
		t.Errorf("a window without a title bar answered %v", err)
	}
	native.MainWindowSetTitlebarHeight = func(_ uintptr, _ float64, failure **byte) bool {
		*failure = native.CString("the window is in full screen")
		return false
	}
	if err := host.SetTitlebarHeight(platform.Window(1), 40); err == nil || err.Error() != "the window is in full screen" {
		t.Errorf("a refused title bar answered %v", err)
	}
}
