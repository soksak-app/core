//go:build linux

package linux

// The observations of a window of the Linux module (src/platform/linux/observation.go) against the native library and a real GTK
// window on the X server.

import (
	"testing"
	"unsafe"

	"github.com/ebitengine/purego"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// observationKind is one observation of a window with its start, its end and the name that its refusal states.
type observationKind struct {
	name  string
	start func(platform.Window, func()) (unsafe.Pointer, error)
	end   func(unsafe.Pointer)
}

// Each observation of a window starts and ends, a widget that is no window is refused with the name of the observation, and the
// first responder observation calls its function when a widget of the window takes the focus.
// contract: platform.linux.window-observations-start-and-report
func TestTheObservationsOfAWindowStartAndReport(t *testing.T) {
	system := current(t)
	gtk, err := purego.Dlopen("libgtk-3.so.0", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		t.Fatal(err)
	}
	var (
		gtkWidgetSetCanFocus func(widget uintptr, can bool)
		gtkWindowSetFocus    func(window, focus uintptr)
	)
	purego.RegisterLibFunc(&gtkWidgetSetCanFocus, gtk, "gtk_widget_set_can_focus")
	purego.RegisterLibFunc(&gtkWindowSetFocus, gtk, "gtk_window_set_focus")
	window := shownTestWindow(t, 40, 40)
	kinds := []observationKind{
		{"first responder", system.ObserveResponder, system.EndResponderObservation},
		{"cursor", system.ObserveCursor, system.EndCursorObservation},
		{"sheet", system.ObserveSheet, system.EndSheetObservation},
	}
	for _, kind := range kinds {
		if observation, err := kind.start(platform.Window(window.fixed), func() {}); err == nil ||
			err.Error() != "the "+kind.name+" of the window cannot be observed" {
			t.Fatalf("the %s observation of a widget that is no window answered %v and %v", kind.name, observation, err)
		}
		observation, err := kind.start(platform.Window(window.window), func() {})
		if err != nil {
			t.Fatal(err)
		}
		kind.end(observation)
	}
	changed := make(chan struct{}, 4)
	observation, err := system.ObserveResponder(platform.Window(window.window), func() { changed <- struct{}{} })
	if err != nil {
		t.Fatal(err)
	}
	defer system.EndResponderObservation(observation)
	onMainThread(func() {
		gtkWidgetSetCanFocus(window.fixed, true)
		gtkWindowSetFocus(window.window, window.fixed)
	})
	<-changed
}
