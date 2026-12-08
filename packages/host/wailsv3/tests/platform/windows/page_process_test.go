//go:build windows

package windows

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/application"

	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The Windows layer registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/windows"
)

// Wails reports no end of a page on Windows, so the adapter delivers the end that the platform of the host reads to the Windows layer,
// which calls each listener of that window and no listener of another window.
// contract: wailsv3.windows.page-process-end-is-delivered-by-the-adapter
func TestTheWindowsLayerDeliversTheEndOfThePageToTheListenersOfItsWindow(t *testing.T) {
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	ender, ok := layer.(adapterplatform.PageEnder)
	if !ok {
		t.Fatal("the Windows layer takes no end of a page")
	}
	app := application.New(application.Options{Name: "soksak-page-process-test"})
	window, other := app.Window.New(), app.Window.New()
	ended := make(chan string, 3)
	layer.WatchPageProcessEnd(window, func() { ended <- "first" })
	layer.WatchPageProcessEnd(window, func() { ended <- "second" })
	layer.WatchPageProcessEnd(other, func() { ended <- "other" })
	ender.EndPage(window)
	if got := map[string]bool{<-ended: true, <-ended: true}; !got["first"] || !got["second"] {
		t.Fatalf("the listeners %v heard the end of the first window, want first and second", got)
	}
	ender.EndPage(other)
	if got := <-ended; got != "other" {
		t.Fatalf("the listener %s heard the end of the other window, want other", got)
	}
	select {
	case name := <-ended:
		t.Fatalf("the listener %s heard an end twice", name)
	default:
	}
}
