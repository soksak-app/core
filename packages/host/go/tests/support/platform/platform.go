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
	// MakeUnreadable makes the folder at path one that the user of the test process can neither read nor search, nor remove
	// with what it holds: the mode 0 of a folder on macOS and Linux. A path in the folder then fails with access denied.
	MakeUnreadable(path string) error
	// MakeUnwritable makes the folder at path one in which the user of the test process can create no file or folder while it
	// still reads and searches it: the mode 0500 of a folder on macOS and Linux.
	MakeUnwritable(path string) error
	// MakeAccessible gives the user of the test process full access to the folder at path and to what it holds again: the
	// mode 0700 of a folder on macOS and Linux.
	MakeAccessible(path string) error
	// DeniedReason is the error of the system for an access that the permissions of a file refuse: EACCES on macOS and Linux.
	DeniedReason() error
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
