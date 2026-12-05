//go:build linux

package linux

import (
	"sync"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	host "github.com/soksak-app/core/packages/host/go/src"
	hostplatform "github.com/soksak-app/core/packages/host/go/src/platform"
	hostlinux "github.com/soksak-app/core/packages/host/go/src/platform/linux"
	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// occlusionListeners are the listeners of the changes of the occlusion of one window: those of the change to visible and those of
// the change to completely covered.
type occlusionListeners struct {
	mu      sync.Mutex
	visible []func()
	covered []func()
}

// occlusions holds the listeners of each window whose occlusion the layer watches, until the observation of the window ends. The
// native library keeps one occlusion observation per window, and a later observation replaces an earlier one, so the layer starts
// one observation for each window and gives each change to every listener of the window.
var occlusions = struct {
	sync.Mutex
	of map[*application.WebviewWindow]*occlusionListeners
}{of: map[*application.WebviewWindow]*occlusionListeners{}}

// WatchOcclusion observes whether the GtkWindow of window is on screen through the native library, because the Wails fork reports
// no occlusion on Linux: it sends its common event WindowShow when a page of the window finished loading and never sends
// WindowHide. The observation starts when the native window exists, as the observation of the end of the page process does
// (WatchPageProcessEnd), and it ends with the window. Each change runs each listener on a goroutine of its own, as Wails runs the
// listeners of its window events, because the library reports the change on the worker while the main thread waits for the
// report, and the host waits for steps of the main thread.
func (layer) WatchOcclusion(window *application.WebviewWindow, visible bool, changed func()) {
	occlusions.Lock()
	listeners, watched := occlusions.of[window]
	if !watched {
		listeners = &occlusionListeners{}
		occlusions.of[window] = listeners
	}
	occlusions.Unlock()
	listeners.mu.Lock()
	if visible {
		listeners.visible = append(listeners.visible, changed)
	} else {
		listeners.covered = append(listeners.covered, changed)
	}
	listeners.mu.Unlock()
	if watched {
		return
	}
	var once sync.Once
	observe := func() {
		once.Do(func() {
			err := hostlinux.ObserveWindowOcclusion(hostplatform.Window(uintptr(window.NativeWindow())), func(onScreen bool) {
				listeners.mu.Lock()
				each := listeners.covered
				if onScreen {
					each = listeners.visible
				}
				each = append([]func(){}, each...)
				listeners.mu.Unlock()
				for _, listener := range each {
					routine.Go("window-occlusion", listener)
				}
			}, func() { forget(window) })
			if err != nil {
				forget(window)
				host.LogError("window occlusion", window.Name()+": "+err.Error())
			}
		})
	}
	window.OnWindowEvent(events.Linux.WindowLoadStarted, func(*application.WindowEvent) { observe() })
	if window.NativeWindow() != nil {
		observe()
	}
}

// forget removes the listeners of window once its observation ended or the library refused it.
func forget(window *application.WebviewWindow) {
	occlusions.Lock()
	delete(occlusions.of, window)
	occlusions.Unlock()
}
