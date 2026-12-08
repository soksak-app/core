//go:build windows

package windows

import "github.com/soksak-app/core/packages/host/go/src/platform"

// MainPageBrowser returns the browser process that runs the main page of window, 0 for a window without one. Call it on the main
// thread, which owns the WebView2 state of the interface.
func MainPageBrowser(window platform.Window) uint32 {
	if view := webview2.pages[uintptr(window)]; view != nil {
		return view.browser
	}
	return 0
}

// MainPageMessages returns the channel that receives the string messages of the main page of window in their order, nil for a window
// without one. Call it on the main thread, which owns the WebView2 state of the interface.
func MainPageMessages(window platform.Window) <-chan string {
	if view := webview2.pages[uintptr(window)]; view != nil {
		return view.messages
	}
	return nil
}
