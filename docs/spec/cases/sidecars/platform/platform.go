// Package platform declares the operations of the operating system that the sidecar fixture program uses and selects the
// implementation of the current operating system. Each platform/<os>/ package registers its implementation with Register in
// init, and the program imports the packages of all operating systems, so only the implementation of the current operating
// system is registered.
package platform

import (
	"os"
	"syscall"
)

// System is the operating system specific behavior of the fixture program.
type System interface {
	// MaxExitCode is the largest exit code that the system keeps.
	MaxExitCode() int
	// IgnoreTerm ignores the terminate signal of a host.
	IgnoreTerm()
	// SignalSelf ends the program by the signal name, or goes on after a signal that does not end it; ignoringTerm is whether
	// ignore-term ran.
	SignalSelf(name string, ignoringTerm bool) error
	// DetachedAttributes are the attributes of a process that starts outside the process group of the program.
	DetachedAttributes() *syscall.SysProcAttr
	// OpenPath opens the file path with flag; a FIFO, or on Windows a named pipe, opens when its other end does.
	OpenPath(path string, flag int) (*os.File, error)
}

// Current is the registered implementation, or nil on a system without one.
var Current System

// Register makes system the implementation of the current operating system.
func Register(system System) { Current = system }
