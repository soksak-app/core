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

// drawsWindowButtons is whether mygo draws the window buttons of its windows on this system.
var drawsWindowButtons bool

// RegisterWindowButtons records that mygo draws the window buttons of its windows on this system over the first row of the page, so
// the adapter gives the host the title bar of its windows (docs/spec/hosts.md#window-buttons).
func RegisterWindowButtons() {
	mu.Lock()
	defer mu.Unlock()
	drawsWindowButtons = true
}

// DrawsWindowButtons reports whether the layer of this system registered that mygo draws the window buttons of its windows.
func DrawsWindowButtons() bool {
	mu.Lock()
	defer mu.Unlock()
	return drawsWindowButtons
}

// shapesWindowInMemory is whether the surface on this system shapes the window of its drawing area when the frames are drawn in memory.
var shapesWindowInMemory bool

// RegisterShapesWindowInMemory records that the surface on this system shapes the window of its drawing area when mygo draws the
// frames in memory, so the covers of the top layer show opaque instead of blended (docs/spec/native-surfaces.md#top-layer).
func RegisterShapesWindowInMemory() {
	mu.Lock()
	defer mu.Unlock()
	shapesWindowInMemory = true
}

// ShapesWindowInMemory reports whether the layer of this system registered that its surface shapes the window drawn in memory.
func ShapesWindowInMemory() bool {
	mu.Lock()
	defer mu.Unlock()
	return shapesWindowInMemory
}
