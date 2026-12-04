// Package platform declares the operations of the operating system that the sok test support uses and selects the
// implementation of the current operating system. Each platform/<os>/ package registers its implementation with Register in
// init, and the support imports the packages of all operating systems, so only the implementation of the current operating
// system is registered.
package platform

import "errors"

// System is the operating system specific behavior of the test support.
type System interface {
	// MakeUnreadable makes the file at path unreadable for each user that its permissions bind, this user included.
	MakeUnreadable(path string) error
	// MakeReadable gives the file at path the private access of its user again, so the folder of the test can be removed.
	MakeReadable(path string) error
	// DeniedRead is the error of the system for a read that the permissions of a file refuse.
	DeniedRead() error
}

var current System

// Register makes system the implementation of the current operating system.
func Register(system System) { current = system }

// Current is the registered implementation. It is an error when no implementation exists for this operating system.
func Current() (System, error) {
	if current == nil {
		return nil, errors.New("no test support implementation is registered for this operating system")
	}
	return current, nil
}
