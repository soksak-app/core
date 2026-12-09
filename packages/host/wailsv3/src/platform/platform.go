// Package platform selects the layer of the operating system of the Wails framework adapter: the layer of each system registers
// the operations whose source differs by system, and the adapter reaches them through Current.
package platform

import (
	"errors"
	"sync"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"
)

// Platform is the operations of the Wails framework adapter whose source differs by operating system.
type Platform interface {
	// WatchPageProcessEnd calls ended each time the web process of the main web view of window ends (docs/spec/hosts.md#process-lifecycle).
	WatchPageProcessEnd(window *application.WebviewWindow, ended func())
	// PageCommitEvent is the window event of Wails for the commit of a navigation of the main web view of a window.
	PageCommitEvent() events.WindowEventType
	// WatchScaleChange calls changed each time the backing scale of window changes.
	WatchScaleChange(window *application.WebviewWindow, changed func())
	// WatchOcclusion calls changed each time window becomes visible, when visible is true, or completely covered, when visible is
	// false.
	WatchOcclusion(window *application.WebviewWindow, visible bool, changed func())
}

// PageEnder is the layer of a system on which Wails reports no end of the page process of a window: the platform of the host reads the
// end from the web view that the adapter gives it, and the adapter delivers it to the layer, which calls the listeners that
// WatchPageProcessEnd added for the window.
type PageEnder interface {
	EndPage(window *application.WebviewWindow)
}

var (
	mu           sync.Mutex
	current      Platform
	linuxOptions application.LinuxOptions
	macOptions   application.MacOptions
)

// RegisterMacOptions registers the macOS options of the application that the layer of darwin decides: the run loop and the worker
// query of the main-thread protocol of the native library (docs/spec/hosts.md#main-thread-of-the-wails-host).
func RegisterMacOptions(options application.MacOptions) {
	mu.Lock()
	defer mu.Unlock()
	macOptions = options
}

// MacOptions returns the macOS options that the layer of darwin registered, and the zero options on a system without that layer,
// which Wails reads only on macOS.
func MacOptions() application.MacOptions {
	mu.Lock()
	defer mu.Unlock()
	return macOptions
}

// RegisterLinuxOptions registers the Linux options of the application that the layer of Linux decides: the run loop and the worker
// query of the main-thread protocol of the native library (docs/spec/hosts.md#main-thread-of-the-wails-host).
func RegisterLinuxOptions(options application.LinuxOptions) {
	mu.Lock()
	defer mu.Unlock()
	linuxOptions = options
}

// LinuxOptions returns the Linux options that the layer of Linux registered, and the zero options on a system without that layer,
// which Wails reads only on Linux.
func LinuxOptions() application.LinuxOptions {
	mu.Lock()
	defer mu.Unlock()
	return linuxOptions
}

// Register registers the layer of the current operating system. A second registration fails.
func Register(p Platform) {
	mu.Lock()
	defer mu.Unlock()
	if current != nil {
		panic("platform: layer registered twice")
	}
	current = p
}

// Current returns the registered layer. It returns an error when no layer is registered, which is the case on a system that has
// no layer.
func Current() (Platform, error) {
	mu.Lock()
	defer mu.Unlock()
	if current == nil {
		return nil, errors.New("no layer of the Wails framework adapter is registered for this system")
	}
	return current, nil
}
