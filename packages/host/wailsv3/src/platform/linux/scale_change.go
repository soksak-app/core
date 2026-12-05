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

// WatchScaleChange observes the scale factor of the GtkWindow of window through the native library, because Wails reports no
// change of the scale of a window on Linux: its common event WindowDPIChanged comes only from Windows. The observation starts
// when the native window exists, as the observation of the end of the page process does (WatchPageProcessEnd). Each change runs
// changed on a goroutine of its own, because the library reports the change on its worker while the main thread waits and the
// host waits for steps of the main thread.
func (layer) WatchScaleChange(window *application.WebviewWindow, changed func()) {
	var once sync.Once
	observe := func() {
		once.Do(func() {
			err := hostlinux.ObserveWindowScale(hostplatform.Window(uintptr(window.NativeWindow())), func(int) {
				routine.Go("window-scale", changed)
			})
			if err != nil {
				host.LogError("window scale", window.Name()+": "+err.Error())
			}
		})
	}
	window.OnWindowEvent(events.Linux.WindowLoadStarted, func(*application.WindowEvent) { observe() })
	if window.NativeWindow() != nil {
		observe()
	}
}
