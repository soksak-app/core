//go:build linux

package linux

import (
	"strings"
	"sync"
	"testing"

	"github.com/ebitengine/purego"
	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	"github.com/soksak-app/core/packages/host/go/tests/support"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// setWindowScale sets the scale of the windows of the default X11 display of GDK with gdk_x11_display_set_window_scale, as a change
// of the setting of the display changes it.
var setWindowScale = sync.OnceValues(func() (func(scale int32), error) {
	library, err := purego.Dlopen("libgdk-3.so.0", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		return nil, err
	}
	var defaultDisplay func() uintptr
	var setScale func(display uintptr, scale int32)
	for _, each := range []struct {
		symbol   string
		function any
	}{{"gdk_display_get_default", &defaultDisplay}, {"gdk_x11_display_set_window_scale", &setScale}} {
		address, err := purego.Dlsym(library, each.symbol)
		if err != nil {
			return nil, err
		}
		// The calls go through the handoff of the main-thread protocol to the main thread, where GDK runs.
		purego.RegisterFuncHandoff(each.function, address)
	}
	return func(scale int32) { setScale(defaultDisplay(), scale) }, nil
})

// The layer observes the scale factor of the GtkWindow of a running window: a change of the scale of the display reaches the
// listener of the window.
// contract: wailsv3.linux.scale-change-is-observed-through-the-library
func TestAChangeOfTheScaleOfAWindowReachesItsListener(t *testing.T) {
	records := support.CaptureLog(t)
	scale, err := setWindowScale()
	if err != nil {
		t.Fatal(err)
	}
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	window := openWindow(t, "scale-change", false)
	loaded := make(chan struct{}, 1)
	window.OnWindowEvent(events.Linux.WindowLoadFinished, func(*application.WindowEvent) { loaded <- struct{}{} })
	changed := make(chan struct{}, 4)
	layer.WatchScaleChange(window, func() { changed <- struct{}{} })
	// The observation starts at the latest when the load of the page starts.
	awaitSignal(t, loaded, "the load of the page")
	t.Cleanup(func() { application.InvokeSync(func() { scale(1) }) })
	application.InvokeSync(func() { scale(2) })
	awaitSignal(t, changed, "the change of the scale")
	if text := records(); strings.Contains(text, "error host window scale") {
		t.Fatalf("the observation logged a failure:\n%s", text)
	}
}
