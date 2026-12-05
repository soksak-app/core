//go:build linux && diagnostics

package linux

// The action of a person is implemented by sp_input_person in packages/native and called through host_api_input_person.h.

import (
	"errors"
	"strings"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var mainSpInputPerson func(window uintptr, action string, x, y float64, nativeError **byte) bool

func init() {
	bind("main_sp_input_person", &mainSpInputPerson)
}

// DispatchPersonInput dispatches in the window the event that GDK gives the application for a press, a move or a scroll of a
// person at the point of the content (docs/spec/endpoint.md).
func (implementation) DispatchPersonInput(window platform.Window, action string, x, y float64) error {
	if strings.IndexByte(action, 0) >= 0 {
		return errors.New("action must be press, move or scroll")
	}
	var nativeError *byte
	done := mainSpInputPerson(uintptr(window), action, x, y, &nativeError)
	if nativeError != nil {
		return errors.New(ownedText(nativeError))
	}
	if !done {
		return errors.New("the action of a person failed without a native reason")
	}
	return nil
}
