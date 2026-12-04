//go:build windows

package windows

import (
	"fmt"
	"os"
	"sync"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// ObserveLayout registers an observer that no transaction calls: the platform has no layout transaction, because BeginLayout
// refuses each one, so no preparation starts and no transaction ends.
func (implementation) ObserveLayout(_, _ func(platform.Window)) error {
	return nil
}

// WatchLayoutEnds has nothing to watch: the platform has no layout transaction.
func (implementation) WatchLayoutEnds(func(platform.Window)) error {
	return nil
}

// framesCall asks the page for the start of its second animation frame after the call. The rendering update of the first frame shows
// the state of the document at the call; the second frame starts at the display refresh after the compositor took that update, so its
// start is the judgement that the window presented the update, by the frames that the display of the window delivered and at any
// refresh rate. A page whose window shows nothing, minimized or hidden, runs no animation frame, so the wait ends when it shows again.
var framesCall = newCall("Runtime.evaluate", map[string]any{
	"expression":   "new Promise((presented) => requestAnimationFrame(() => requestAnimationFrame(() => presented())))",
	"awaitPromise": true,
})

// afterPresentation calls done on the UI thread after the page of the web view presented the rendering update that shows the state of
// its document at the call, or with the failure of the wait, such as the navigation that replaced the document.
func (v *nativeWebview) afterPresentation(done func(error)) error {
	return v.callDevTools(framesCall, func(err error) {
		if err != nil {
			done(fmt.Errorf("presentation wait: %w", err))
			return
		}
		done(nil)
	})
}

// AfterPresentation calls done on the UI thread after the main page of the window presented the rendering update that shows its document
// at the call. done takes no failure, so a failed wait writes its failure to standard error and calls done, because the caller waits for
// the readiness of the page and a wait that ended without a presentation is the end of that readiness. Call it on the UI thread.
func (implementation) AfterPresentation(window platform.Window, done func()) error {
	view, err := mainWebviewOf(window)
	if err != nil {
		return fmt.Errorf("native presentation: %w", err)
	}
	return view.afterPresentation(func(err error) {
		if err != nil {
			fmt.Fprintf(os.Stderr, "native presentation: window %#x: %v\n", uintptr(window), err)
		}
		done()
	})
}

// AfterDrawn calls done on the UI thread after the main page of the window presented the rendering update that shows the drawing of the
// preparation ticket, or with the failure of the wait: the presentation that follows the drawing notice of the ticket, which the page
// posts as a web message (drawing_notice.go). A window that closes first ends the wait with its failure. Call it on the UI thread.
func (implementation) AfterDrawn(window platform.Window, ticket uint64, done func(error)) error {
	view, err := mainWebviewOf(window)
	if err != nil {
		return fmt.Errorf("drawing presentation: %w", err)
	}
	view.afterDrawn(ticket, done)
	return nil
}

// presentation is the presentation of the main page of a window that MainPresentation made: its wait is the presentation wait of the
// main web view of the window at the time that the wait runs.
type presentation struct{ window platform.Window }

// presentations holds each presentation until the settled wait that takes it releases it, because its owner holds only its address.
var presentations = struct {
	sync.Mutex
	of map[unsafe.Pointer]*presentation
}{of: map[unsafe.Pointer]*presentation{}}

// MainPresentation makes the presentation of the main page of the window, which the caller owns until it passes it to AfterSettled.
// Call it on the UI thread.
func (implementation) MainPresentation(window platform.Window) (unsafe.Pointer, error) {
	if _, err := mainWebviewOf(window); err != nil {
		return nil, fmt.Errorf("native presentation: %w", err)
	}
	made := &presentation{window: window}
	address := unsafe.Pointer(made)
	presentations.Lock()
	presentations.of[address] = made
	presentations.Unlock()
	return address, nil
}

// AfterSettled takes the presentation present, which MainPresentation made, and releases it: the platform has no settled wait yet.
func (implementation) AfterSettled(_ platform.Window, present unsafe.Pointer, _ func(float64, error)) error {
	releasePresentation(present)
	return unsupported("native presentation")
}

// releasePresentation releases the presentation at address.
func releasePresentation(address unsafe.Pointer) {
	presentations.Lock()
	delete(presentations.of, address)
	presentations.Unlock()
}
