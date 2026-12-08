// Package platform declares the operations of the operating system that the host test support uses and selects the
// implementation of the current operating system. Each platform/<os>/ package registers its implementation with Register in
// init, and the support imports the packages of all operating systems, so only the implementation of the current operating
// system is registered.
package platform

import (
	"errors"
	"testing"
)

// System is the operating system specific behavior of the host test support.
type System interface {
	// IsolateUserEnvironment keeps the variables of the user that the system holds apart from a shell, which the user PATH
	// registration edits (docs/spec/cli.md#user-path-registration), in a store of the test until the test ends, so a check never
	// changes the variables of the person; on a system that holds no such variables it does nothing.
	IsolateUserEnvironment(t testing.TB)
	// UserPath is the value of the user variable Path that IsolateUserEnvironment keeps for the test, which a new logon appends to
	// the PATH of the system, or "" on a system that holds no such variable.
	UserPath(t testing.TB) string
}

var current System

// Register makes system the implementation of the current operating system.
func Register(system System) { current = system }

// Current is the registered implementation. It is an error when no implementation exists for this operating system.
func Current() (System, error) {
	if current == nil {
		return nil, errors.New("no host test support implementation is registered for this operating system")
	}
	return current, nil
}
