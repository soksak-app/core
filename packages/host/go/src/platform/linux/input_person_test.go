//go:build linux && diagnostics

package linux

import (
	"testing"
	"unsafe"
)

// contract: platform.linux.person-action-answers-the-refusal-of-the-library
func TestTheActionOfAPersonAnswersTheRefusalOfTheLibraryAndFreesIt(t *testing.T) {
	savedPerson, savedFree := mainSpInputPerson, free
	t.Cleanup(func() { mainSpInputPerson, free = savedPerson, savedFree })
	freed := 0
	free = func(unsafe.Pointer) { freed++ }
	type call struct {
		window uintptr
		action string
		x, y   float64
	}
	var calls []call
	mainSpInputPerson = func(window uintptr, action string, x, y float64, nativeError **byte) bool {
		calls = append(calls, call{window, action, x, y})
		if action == "press" {
			*nativeError = text("a press of a person reaches only the key window")
			return false
		}
		return true
	}
	if err := (implementation{}).DispatchPersonInput(3, "move", 10, 20); err != nil {
		t.Fatalf("a dispatched move answered %v", err)
	}
	err := (implementation{}).DispatchPersonInput(3, "press", 10, 20)
	if err == nil || err.Error() != "a press of a person reaches only the key window" || freed != 1 {
		t.Fatalf("a refused press answered %v and freed %d texts, want the refusal of the library and one free", err, freed)
	}
	if len(calls) != 2 || calls[0] != (call{3, "move", 10, 20}) {
		t.Fatalf("the library received %v", calls)
	}
}

// contract: platform.linux.person-action-refuses-a-nul
func TestTheActionOfAPersonRefusesANULBeforeTheLibrary(t *testing.T) {
	saved := mainSpInputPerson
	t.Cleanup(func() { mainSpInputPerson = saved })
	mainSpInputPerson = func(uintptr, string, float64, float64, **byte) bool {
		t.Fatal("an action with NUL reached the library")
		return false
	}
	if err := (implementation{}).DispatchPersonInput(3, "press\x00", 1, 1); err == nil || err.Error() != "action must be press, move or scroll" {
		t.Fatalf("an action with NUL answered %v", err)
	}
}

// contract: platform.linux.person-action-failure-without-a-reason-is-named
func TestTheActionOfAPersonNamesAFailureWithoutANativeReason(t *testing.T) {
	saved := mainSpInputPerson
	t.Cleanup(func() { mainSpInputPerson = saved })
	mainSpInputPerson = func(uintptr, string, float64, float64, **byte) bool { return false }
	if err := (implementation{}).DispatchPersonInput(3, "move", 1, 1); err == nil ||
		err.Error() != "the action of a person failed without a native reason" {
		t.Fatalf("a failure without a reason answered %v", err)
	}
}
