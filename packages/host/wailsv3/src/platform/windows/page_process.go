//go:build windows

package windows

import (
	"sync"

	"github.com/wailsapp/wails/v3/pkg/application"

	"github.com/soksak-app/core/packages/host/go/src/routine"
	"github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// layer is the platform.Platform of Windows.
type layer struct{}

func init() { platform.Register(layer{}) }

// pageEnds holds the listeners of the end of the page process of each window.
var pageEnds = struct {
	sync.Mutex
	of map[*application.WebviewWindow][]func()
}{of: map[*application.WebviewWindow][]func(){}}

// WatchPageProcessEnd adds ended to the listeners of the end of the page process of window, which EndPage calls. Wails reports no end
// of a page on Windows: it loads the page again itself after the renderer of the page failed. The platform of the host observes the
// process failures of the WebView2 that the adapter gives it when Wails builds the web view of a window, also again after Wails built
// it anew, and the adapter delivers each end through EndPage. The listeners of a window that closed are removed at the next watch,
// because Wails announces the close of a window only with a request that the host may refuse.
func (layer) WatchPageProcessEnd(window *application.WebviewWindow, ended func()) {
	open := map[*application.WebviewWindow]bool{window: true}
	for _, each := range application.Get().Window.GetAll() {
		if webview, ok := each.(*application.WebviewWindow); ok {
			open[webview] = true
		}
	}
	pageEnds.Lock()
	defer pageEnds.Unlock()
	for watched := range pageEnds.of {
		if !open[watched] {
			delete(pageEnds.of, watched)
		}
	}
	pageEnds.of[window] = append(pageEnds.of[window], ended)
}

// EndPage runs each listener of the end of the page process of window on a goroutine of its own, because the platform reports the end
// on the UI thread and the host waits for steps of the UI thread.
func (layer) EndPage(window *application.WebviewWindow) {
	pageEnds.Lock()
	each := append([]func(){}, pageEnds.of[window]...)
	pageEnds.Unlock()
	for _, ended := range each {
		routine.Go("page-process-end", ended)
	}
}
