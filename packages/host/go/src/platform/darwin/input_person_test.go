//go:build darwin && diagnostics

package darwin

// The action of a person of the Go module against the answers of the native library. The library dispatches the action through
// AppKit on the main thread, which a test of this package does not run, so the test replaces the bound function with one that
// answers as the library answers, in a text that the library allocates, which the module frees.

import (
	"testing"
	"unsafe"
)

// A dispatched action answers no error, and a refused one answers the refusal of the library and frees it.
// contract: platform.darwin.person-action-answers-the-refusal-of-the-library
func TestTheActionOfAPersonAnswersTheRefusalOfTheLibraryAndFreesIt(t *testing.T) {
	savedPerson, savedFree := diagnosticNative.MainSpInputPerson, native.Free
	t.Cleanup(func() { diagnosticNative.MainSpInputPerson, native.Free = savedPerson, savedFree })
	var refusal *byte
	freed := 0
	native.Free = func(pointer unsafe.Pointer) {
		if refusal != nil && pointer == unsafe.Pointer(refusal) {
			freed++
		}
		savedFree(pointer)
	}
	type call struct {
		window uintptr
		action string
		x, y   float64
	}
	var calls []call
	diagnosticNative.MainSpInputPerson = func(window uintptr, action *byte, x, y float64, nativeError **byte) bool {
		calls = append(calls, call{window, native.GoString(action), x, y})
		if native.GoString(action) == "press" {
			refusal = native.CString("a press of a person reaches only the key window")
			*nativeError = refusal
			return false
		}
		return true
	}
	if err := (implementation{}).DispatchPersonInput(3, "move", 10, 20); err != nil {
		t.Fatalf("a dispatched move answered %v", err)
	}
	err := (implementation{}).DispatchPersonInput(3, "press", 10, 20)
	if err == nil || err.Error() != "a press of a person reaches only the key window" || freed != 1 {
		t.Fatalf("a refused press answered %v and freed the refusal %d times, want the refusal of the library and one free", err, freed)
	}
	if len(calls) != 2 || calls[0] != (call{3, "move", 10, 20}) {
		t.Fatalf("the library received %v", calls)
	}
}

// An action with a NUL byte is refused before the library.
// contract: platform.darwin.person-action-refuses-a-nul
func TestTheActionOfAPersonRefusesANULBeforeTheLibrary(t *testing.T) {
	saved := diagnosticNative.MainSpInputPerson
	t.Cleanup(func() { diagnosticNative.MainSpInputPerson = saved })
	diagnosticNative.MainSpInputPerson = func(uintptr, *byte, float64, float64, **byte) bool {
		t.Error("an action with NUL reached the library")
		return true
	}
	if err := (implementation{}).DispatchPersonInput(3, "press\x00", 1, 1); err == nil || err.Error() != "action must be press, move or scroll" {
		t.Fatalf("an action with NUL answered %v", err)
	}
}

// A failure of the library without a reason is named.
// contract: platform.darwin.person-action-failure-without-a-reason-is-named
func TestTheActionOfAPersonNamesAFailureWithoutANativeReason(t *testing.T) {
	saved := diagnosticNative.MainSpInputPerson
	t.Cleanup(func() { diagnosticNative.MainSpInputPerson = saved })
	diagnosticNative.MainSpInputPerson = func(uintptr, *byte, float64, float64, **byte) bool { return false }
	if err := (implementation{}).DispatchPersonInput(3, "move", 1, 1); err == nil ||
		err.Error() != "the action of a person failed without a native reason" {
		t.Fatalf("a failure without a reason answered %v", err)
	}
}
