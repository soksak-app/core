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
	"github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// layer is the platform.Platform of Linux.
type layer struct{}

func init() { platform.Register(layer{}) }

// WatchPageProcessEnd observes the end of the web process of the main web view of window through the native library, because
// Wails reports the end only on macOS (docs/spec/hosts.md#linux-state). Wails creates the native window and its web view together
// when it runs the window and starts the first load of the web view right after, so the observation starts at once for a window
// that runs and otherwise at the first start of a load of window, which Wails reports only on Linux. Each end is written with its
// reason, ended runs on a goroutine of its own, because the library reports the end on its worker while the main thread waits and
// the host waits for steps of the main thread, and the adapter then loads the page again, as Wails does on macOS.
func (layer) WatchPageProcessEnd(window *application.WebviewWindow, ended func()) {
	var once sync.Once
	observe := func() {
		once.Do(func() {
			name := window.Name()
			err := hostlinux.ObserveMainPageEnd(hostplatform.Window(uintptr(window.NativeWindow())), func(reason string) {
				host.LogInfo("web view process", name+": page process ended: "+reason)
				routine.Go("page-process-end", func() {
					ended()
					window.Reload()
				})
			})
			if err != nil {
				host.LogError("web view process", name+": "+err.Error())
			}
		})
	}
	window.OnWindowEvent(events.Linux.WindowLoadStarted, func(*application.WindowEvent) { observe() })
	if window.NativeWindow() != nil {
		observe()
	}
}
