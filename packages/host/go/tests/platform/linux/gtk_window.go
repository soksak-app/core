//go:build linux

package linux

// The GTK windows of the Linux platform tests and the steps of the main thread. GTK 3 and the X11 backend of GDK give the windows,
// as the framework adapter gives them to the host. The main goroutine runs the default GLib main context on the main thread
// (linux_test.go), and the tests run on goroutines of their own, so every GTK call of this file runs on the main thread as a step
// of onMainThread.

import (
	"fmt"
	"sync"
	"sync/atomic"
	"testing"
	"unsafe"

	"github.com/ebitengine/purego"
)

// gtkWindowToplevel is GTK_WINDOW_TOPLEVEL of GtkWindowType.
const gtkWindowToplevel = 0

var (
	gdkSetAllowedBackends    func(backends string)
	gdkX11WindowGetXid       func(window uintptr) uint64
	gtkInitCheck             func(argc, argv uintptr) int32
	gtkWindowNew             func(kind int32) uintptr
	gtkFixedNew              func() uintptr
	gtkContainerAdd          func(container, widget uintptr)
	gtkWindowMove            func(window uintptr, x, y int32)
	gtkWindowSetDefaultSize  func(window uintptr, width, height int32)
	gtkWidgetShowAll         func(widget uintptr)
	gtkWidgetDestroy         func(widget uintptr)
	gtkWidgetGetWindow       func(widget uintptr) uintptr
	gObjectSignalConnectData func(instance uintptr, signal string, handler, data, destroy uintptr, flags int32) uint64
	mapEventHandler          uintptr
	windowsLock              sync.Mutex
	windowsByWidget          = map[uintptr]*testWindow{}
)

// mainThread holds the steps that onMainThread queued and the signal that makes the main loop run them.
var mainThread struct {
	sync.Mutex
	steps  []func()
	signal func()
}

// onMainThread runs step on the main thread and returns when it returned. A step does not call it, because the main thread waits
// for no step of its own.
func onMainThread(step func()) {
	done := make(chan struct{})
	mainThread.Lock()
	mainThread.steps = append(mainThread.steps, func() {
		defer close(done)
		step()
	})
	mainThread.Unlock()
	mainThread.signal()
	<-done
}

// runMainThreadSteps runs the queued steps. The main loop calls it on the main thread.
func runMainThreadSteps() {
	mainThread.Lock()
	steps := mainThread.steps
	mainThread.steps = nil
	mainThread.Unlock()
	for _, step := range steps {
		step()
	}
}

// startGTK loads GTK and initializes it on the X11 backend of GDK on the calling thread, the main thread of the process. The display
// is the X server of DISPLAY, which xvfb-run gives the test.
func startGTK() error {
	libraries := map[string]uintptr{}
	for _, name := range []string{"libgdk-3.so.0", "libgtk-3.so.0", "libgobject-2.0.so.0"} {
		handle, err := purego.Dlopen(name, purego.RTLD_NOW|purego.RTLD_GLOBAL)
		if err != nil {
			return fmt.Errorf("load %s: %w", name, err)
		}
		libraries[name] = handle
	}
	gdk, gtk, gobject := libraries["libgdk-3.so.0"], libraries["libgtk-3.so.0"], libraries["libgobject-2.0.so.0"]
	purego.RegisterLibFunc(&gdkSetAllowedBackends, gdk, "gdk_set_allowed_backends")
	purego.RegisterLibFunc(&gdkX11WindowGetXid, gdk, "gdk_x11_window_get_xid")
	purego.RegisterLibFunc(&gtkInitCheck, gtk, "gtk_init_check")
	purego.RegisterLibFunc(&gtkWindowNew, gtk, "gtk_window_new")
	purego.RegisterLibFunc(&gtkFixedNew, gtk, "gtk_fixed_new")
	purego.RegisterLibFunc(&gtkContainerAdd, gtk, "gtk_container_add")
	purego.RegisterLibFunc(&gtkWindowMove, gtk, "gtk_window_move")
	purego.RegisterLibFunc(&gtkWindowSetDefaultSize, gtk, "gtk_window_set_default_size")
	purego.RegisterLibFunc(&gtkWidgetShowAll, gtk, "gtk_widget_show_all")
	purego.RegisterLibFunc(&gtkWidgetDestroy, gtk, "gtk_widget_destroy")
	purego.RegisterLibFunc(&gtkWidgetGetWindow, gtk, "gtk_widget_get_window")
	purego.RegisterLibFunc(&gObjectSignalConnectData, gobject, "g_signal_connect_data")
	mapEventHandler = purego.NewCallback(mapped)
	gdkSetAllowedBackends("x11")
	// GTK takes no arguments.
	if gtkInitCheck(0, 0) == 0 {
		return fmt.Errorf("GTK did not open the X11 display of DISPLAY")
	}
	return nil
}

// testWindow is a toplevel GtkWindow of 320 x 200 with a GtkFixed child, the view that holds the surfaces of a window
// (host_api_window.c). The test that created it destroys it with destroy, or its cleanup does.
type testWindow struct {
	window uintptr
	// fixed is the GtkFixed child of the window, a widget that is no window.
	fixed uintptr
	// destroyed destroys the window once, in the test or in its cleanup.
	destroyed sync.Once
	// isMapped reports whether the X server mapped the window, and mappedOnce closes shown at the first map.
	isMapped   atomic.Bool
	mappedOnce sync.Once
	shown      chan struct{}
}

// mapped is the handler of the signal map-event, which GTK calls on the main thread: it records that the X server mapped widget.
func mapped(widget, _, _ uintptr) uintptr {
	windowsLock.Lock()
	window := windowsByWidget[widget]
	windowsLock.Unlock()
	if window == nil {
		panic(fmt.Sprintf("map-event arrived for the widget %#x, which no test window holds", widget))
	}
	window.isMapped.Store(true)
	window.mappedOnce.Do(func() { close(window.shown) })
	return 0
}

// newTestWindow creates a window at x, y without showing it.
func newTestWindow(t *testing.T, x, y int32) *testWindow {
	t.Helper()
	window := &testWindow{shown: make(chan struct{})}
	onMainThread(func() {
		window.window = gtkWindowNew(gtkWindowToplevel)
		window.fixed = gtkFixedNew()
		gtkContainerAdd(window.window, window.fixed)
		gtkWindowSetDefaultSize(window.window, 320, 200)
		gtkWindowMove(window.window, x, y)
		windowsLock.Lock()
		windowsByWidget[window.window] = window
		windowsLock.Unlock()
		gObjectSignalConnectData(window.window, "map-event", mapEventHandler, 0, 0, 0)
	})
	t.Cleanup(window.destroy)
	return window
}

// destroy destroys the window and the widgets in it; a later call changes nothing.
func (w *testWindow) destroy() {
	w.destroyed.Do(func() {
		onMainThread(func() { gtkWidgetDestroy(w.window) })
		windowsLock.Lock()
		delete(windowsByWidget, w.window)
		windowsLock.Unlock()
	})
}

// shownTestWindow creates a window at x, y and returns once the X server mapped it.
func shownTestWindow(t *testing.T, x, y int32) *testWindow {
	t.Helper()
	window := newTestWindow(t, x, y)
	onMainThread(func() { gtkWidgetShowAll(window.window) })
	window.waitMapped()
	return window
}

// number is the X window number of the realized window.
func (w *testWindow) number() int {
	var number uint64
	onMainThread(func() { number = gdkX11WindowGetXid(gtkWidgetGetWindow(w.window)) })
	return int(number)
}

// pointerOf returns a handle of GTK as a pointer, the form of a view handle of the host. The handle is the address of an object
// that GTK allocated, which the Go collector does not manage.
func pointerOf(handle uintptr) unsafe.Pointer { return *(*unsafe.Pointer)(unsafe.Pointer(&handle)) }

// mapped reports whether the X server mapped the window.
func (w *testWindow) mapped() bool { return w.isMapped.Load() }

// waitMapped returns once the X server mapped the window. The main thread delivers the map event while it runs the main context.
func (w *testWindow) waitMapped() { <-w.shown }
