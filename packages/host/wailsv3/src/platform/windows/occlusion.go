//go:build windows

package windows

import (
	"sync"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	host "github.com/soksak-app/core/packages/host/go/src"
	hostplatform "github.com/soksak-app/core/packages/host/go/src/platform"
	hostwindows "github.com/soksak-app/core/packages/host/go/src/platform/windows"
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
// platform of the host keeps one occlusion observation per window, and a later observation replaces an earlier one, so the layer
// starts one observation for each window and gives each change to every listener of the window.
var occlusions = struct {
	sync.Mutex
	of map[*application.WebviewWindow]*occlusionListeners
}{of: map[*application.WebviewWindow]*occlusionListeners{}}

// WatchOcclusion observes whether the window of window is on the screen through the platform of the host, because Wails sends its
// events WindowShow and WindowHide on Windows at WM_SHOWWINDOW alone: a cloak of the window, which the host keeps until the first page
// is drawn, and the minimize change the state without them. The observation starts on the UI thread, whose message loop delivers the
// changes, once the native window exists: at once for a window that runs and otherwise at its first show, which precedes the end of
// the cloak. It ends with the window. Each change runs each listener on a goroutine of its own, as Wails runs the listeners of its
// window events, because the platform reports the change on the UI thread and the host waits for steps of the UI thread.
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
			application.InvokeAsync(func() {
				err := hostwindows.ObserveWindowOcclusion(hostplatform.Window(uintptr(window.NativeWindow())), func(onScreen bool) {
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
		})
	}
	window.OnWindowEvent(events.Windows.WindowShow, func(*application.WindowEvent) { observe() })
	if window.NativeWindow() != nil {
		observe()
	}
}

// forget removes the listeners of window once its observation ended or the platform refused it.
func forget(window *application.WebviewWindow) {
	occlusions.Lock()
	delete(occlusions.of, window)
	occlusions.Unlock()
}
