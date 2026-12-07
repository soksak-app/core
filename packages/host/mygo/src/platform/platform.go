// Package platform holds what the layer of an operating system of the mygo framework adapter declares to the adapter: the layer of
// Linux registers the run loop and the worker query of the main-thread protocol of the native library, which the adapter gives the
// application before it runs (docs/spec/hosts.md#mygo-on-linux).
package platform

import (
	"errors"
	"sync"
)

// MainThread is the run loop and the worker query of the main-thread protocol of the native library, the C functions that
// App.SetLinuxMainThread of mygo takes.
type MainThread struct {
	RunLoop, WorkerQuery uintptr
}

var (
	mu         sync.Mutex
	mainThread MainThread
)

// RegisterMainThread registers the run loop and the worker query of the main-thread protocol that the layer of the system started.
// A registration without one of them and a second registration panic.
func RegisterMainThread(functions MainThread) {
	mu.Lock()
	defer mu.Unlock()
	if functions.RunLoop == 0 || functions.WorkerQuery == 0 {
		panic(errors.New("platform: the main thread is registered without its run loop or its worker query"))
	}
	if mainThread.RunLoop != 0 {
		panic(errors.New("platform: the main thread is registered twice"))
	}
	mainThread = functions
}

// RegisteredMainThread returns the functions that the layer of this system registered, and the zero MainThread on a system whose
// layer registers none.
func RegisteredMainThread() MainThread {
	mu.Lock()
	defer mu.Unlock()
	return mainThread
}
