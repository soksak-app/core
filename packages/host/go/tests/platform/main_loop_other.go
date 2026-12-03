//go:build !darwin && !linux

package platform

import (
	"fmt"
	"runtime"
)

// MainLoop is the run loop of the main thread of a test process. StartMainLoop makes none on this operating system, whose tests of the
// Go language host library have no main loop yet.
type MainLoop struct{}

// StartMainLoop answers that the main loop of the tests is not implemented on this operating system.
func StartMainLoop(func()) (*MainLoop, error) {
	return nil, fmt.Errorf("the main loop of the tests is not implemented on %s", runtime.GOOS)
}

// Run is never reached, because StartMainLoop makes no loop.
func (*MainLoop) Run() { notImplemented("the main loop of the tests") }

// Signal is never reached, because StartMainLoop makes no loop.
func (*MainLoop) Signal() { notImplemented("the main loop of the tests") }

// Stop is never reached, because StartMainLoop makes no loop.
func (*MainLoop) Stop() { notImplemented("the main loop of the tests") }

// IsMainThread is not implemented on this operating system.
func IsMainThread() bool {
	notImplemented("the main-thread query of the tests")
	return false
}

func notImplemented(what string) {
	panic(fmt.Sprintf("%s is not implemented on %s", what, runtime.GOOS))
}
