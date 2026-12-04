//go:build linux && diagnostics

package linux

// Reads and selects the keyboard input source. The implementation is input_source.c of packages/native, which selects the engines
// of IBus and holds the engine of each role, called through host_api_input_source.h; the library answers a selection through the
// diagnostic callback native_input_source_adopted with the handle that the selection took. It is included only in diagnostic
// builds.

import (
	"errors"
	"fmt"
	"strings"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The Linux module selects keyboard input sources in a diagnostic build.
var _ platform.InputSources = implementation{}

var (
	inputSourceCurrent        func() *byte
	inputSourceRoleIdentifier func(role string) *byte
	inputSourceIdentifierRole func(identifier *byte) *byte
	inputSourceSelectAndAwait func(identifier string, callback uintptr)
	endInputSourceSelection   func(callback uintptr, reason string)
)

func init() {
	bind("main_sp_input_source_current", &inputSourceCurrent)
	bind("inputSourceRoleIdentifier", &inputSourceRoleIdentifier)
	bind("inputSourceIdentifierRole", &inputSourceIdentifierRole)
	bind("inputSourceSelectAndAwait", &inputSourceSelectAndAwait)
	bind("endInputSourceSelection", &endInputSourceSelection)
}

// InputSource returns the role of the global engine of IBus, "" for an engine without a role, and its engine name. Call it in a
// main-thread step.
func (implementation) InputSource() (string, string, error) {
	pointer := inputSourceCurrent()
	if pointer == nil {
		return "", "", errors.New("the selected keyboard input source could not be read: the application log names the reason")
	}
	defer free(unsafe.Pointer(pointer))
	// The role is a static string of the role table of packages/native, or nil.
	role := inputSourceIdentifierRole(pointer)
	return goString(role), goString(pointer), nil
}

// SelectInputSource selects the engine of role and waits until IBus reported it. Call it in a main-thread step.
func (implementation) SelectInputSource(role string, adopted func(error)) (end func(reason string)) {
	if adopted == nil {
		panic("input source selection requires an adoption callback")
	}
	if strings.IndexByte(role, 0) >= 0 {
		adopted(errors.New("input source role contains NUL"))
		return func(string) {}
	}
	identifier := inputSourceRoleIdentifier(role)
	if identifier == nil {
		adopted(fmt.Errorf("the input source role %q has no input source on linux", role))
		return func(string) {}
	}
	return selectAndAwait(goString(identifier), adopted)
}

// RestoreInputSource selects the engine with identifier source and waits until IBus reported it. Call it in a main-thread step.
func (implementation) RestoreInputSource(source string, adopted func(error)) (end func(reason string)) {
	if adopted == nil {
		panic("input source selection requires an adoption callback")
	}
	if strings.IndexByte(source, 0) >= 0 {
		adopted(errors.New("input source identifier contains NUL"))
		return func(string) {}
	}
	return selectAndAwait(source, adopted)
}

// selectAndAwait selects the engine identifier and returns the end of its wait. The handle is never used again after its
// adoption, so an end after the adoption ends no later selection.
func selectAndAwait(identifier string, adopted func(error)) (end func(reason string)) {
	handle := uintptr(handles.NewHandle(adopted))
	inputSourceSelectAndAwait(identifier, handle)
	return func(reason string) {
		// A reason holds no NUL; one that does is named up to its first NUL, as the C text of the library holds it.
		if end := strings.IndexByte(reason, 0); end >= 0 {
			reason = reason[:end]
		}
		endInputSourceSelection(handle, reason)
	}
}

// inputSourceAdopted is the diagnostic callback native_input_source_adopted: it gives the end of the selection of handle to its
// adoption, which the library calls once.
func inputSourceAdopted(value uintptr, failure *byte) {
	handle := handles.Handle(value)
	adopted := handle.Value().(func(error))
	handle.Delete()
	if failure == nil {
		adopted(nil)
		return
	}
	adopted(errors.New(goString(failure)))
}
