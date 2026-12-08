// Package platform holds the operating system specific parts of the file watch library and selects the implementation of the
// current operating system. Each platform/<os>/ package registers its implementation with Register in init, and the library
// imports the packages of all operating systems, so only the implementation of the current operating system is registered.
package platform

import "errors"

// Platform is the operating system specific behavior of the library.
type Platform interface {
	// RaiseDescriptorLimit raises the soft limit of open descriptors of the process to its hard limit: the kqueue backend holds a
	// descriptor for each watched folder and file.
	RaiseDescriptorLimit() error
	// Folders answers the names of the folders directly in path, without symbolic links, through a read that keeps no process from
	// removing path or its entries meanwhile.
	Folders(path string) ([]string, error)
	// EndedWatch answers whether err, the error of the removal of the system watch of a path, says that the system had already
	// ended that watch by itself, as it does when the watched path is removed.
	EndedWatch(err error) bool
}

var current Platform

// Register sets the implementation of the current operating system.
func Register(implementation Platform) { current = implementation }

// Current returns the implementation of the current operating system.
func Current() (Platform, error) {
	if current == nil {
		return nil, errors.New("file watch: no platform implementation is registered for this operating system")
	}
	return current, nil
}
