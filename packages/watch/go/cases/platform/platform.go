// Package platform holds the operating system specific parts of the runner of the file watch cases: the count of the open
// descriptors of the process and the soft limit of open descriptors that a case sets. Each platform/<os>/ package registers its
// implementation with Register in init, and the runner imports the packages of all operating systems.
package platform

import "errors"

// Descriptors reads and limits the open descriptors of the process.
type Descriptors interface {
	// Count counts the open descriptors of the process.
	Count() (int, error)
	// Limit sets the soft limit of open descriptors and returns the function that restores the limit before it.
	Limit(soft uint64) (restore func() error, err error)
}

var current Descriptors

// Register sets the implementation of the current operating system.
func Register(implementation Descriptors) { current = implementation }

// Current returns the implementation of the current operating system.
func Current() (Descriptors, error) {
	if current == nil {
		return nil, errors.New("file watch cases: no platform implementation is registered for this operating system")
	}
	return current, nil
}
