//go:build linux

package linux

import (
	"strings"
	"testing"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	"github.com/soksak-app/core/packages/host/go/tests/support"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// The layer observes whether the GtkWindow of a running window is on screen: each listener of a window hears the show of the window
// as the change to visible and its hide as the change to covered, through one observation of the window.
// contract: wailsv3.linux.occlusion-is-observed-through-the-library
func TestEachListenerOfAWindowHearsItsShowAndItsHide(t *testing.T) {
	records := support.CaptureLog(t)
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	window := openWindow(t, "occlusion", true)
	loaded := make(chan struct{}, 1)
	window.OnWindowEvent(events.Linux.WindowLoadFinished, func(*application.WindowEvent) { loaded <- struct{}{} })
	visible, covered := make(chan struct{}, 4), make(chan struct{}, 4)
	otherVisible, otherCovered := make(chan struct{}, 4), make(chan struct{}, 4)
	layer.WatchOcclusion(window, true, func() { visible <- struct{}{} })
	layer.WatchOcclusion(window, false, func() { covered <- struct{}{} })
	layer.WatchOcclusion(window, true, func() { otherVisible <- struct{}{} })
	layer.WatchOcclusion(window, false, func() { otherCovered <- struct{}{} })
	// The observation starts at the latest when the load of the page starts.
	awaitSignal(t, loaded, "the load of the page")
	window.Show()
	awaitSignal(t, visible, "the change to visible of the first listener")
	awaitSignal(t, otherVisible, "the change to visible of the second listener")
	window.Hide()
	awaitSignal(t, covered, "the change to covered of the first listener")
	awaitSignal(t, otherCovered, "the change to covered of the second listener")
	if text := records(); strings.Contains(text, "error host window occlusion") {
		t.Fatalf("the observation logged a failure:\n%s", text)
	}
}
