//go:build linux

package linux

// The web view operations of the Linux module (src/platform/linux/webview.go) against the shared native library and a real
// WebKitWebView in a GTK window on the X server. Each GTK and WebKit call of this file runs on the main thread as a step of
// onMainThread, and each wait of a test follows a signal of GTK or WebKit, a callback of the library or the exit of a process.

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"runtime"
	"strconv"
	"strings"
	"sync"
	"testing"

	"github.com/ebitengine/purego"
	"golang.org/x/sys/unix"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	hostlinux "github.com/soksak-app/core/packages/host/go/src/platform/linux"
)

// webkitLoadFinished is WEBKIT_LOAD_FINISHED of WebKitLoadEvent.
const webkitLoadFinished = 3

// The functions of WebKitGTK, GTK and the native library that the web view tests call, and the signal handlers that GTK calls.
var (
	webkitWebContextNew              func() uintptr
	webkitWebViewNewWithContext      func(context uintptr) uintptr
	webkitWebViewLoadHTML            func(view uintptr, content string, base *byte)
	webkitWebViewTerminateWebProcess func(view uintptr)
	gtkWidgetShow                    func(widget uintptr)
	gtkWidgetSetSizeRequest          func(widget uintptr, width, height int32)
	gtkWidgetGetRealized             func(widget uintptr) int32
	gtkWidgetGetParentWindow         func(widget uintptr) uintptr
	gObjectUnref                     func(object uintptr)
	spWindowInputHolds               func(window uintptr, x, y int32) bool
	loadChangedHandler               uintptr
	realizeHandler                   uintptr
	webLibraries                     = sync.OnceValue(loadWebLibraries)
)

// signalReceivers holds the function of each connected signal handler by the number that GTK passes as the data of the handler.
var signalReceivers struct {
	sync.Mutex
	last      uintptr
	receivers map[uintptr]func(argument uintptr)
}

// receive keeps receiver and returns the number that a handler passes to it.
func receive(receiver func(argument uintptr)) uintptr {
	signalReceivers.Lock()
	defer signalReceivers.Unlock()
	if signalReceivers.receivers == nil {
		signalReceivers.receivers = map[uintptr]func(uintptr){}
	}
	signalReceivers.last++
	signalReceivers.receivers[signalReceivers.last] = receiver
	return signalReceivers.last
}

// deliver calls the receiver of the number data with argument.
func deliver(data, argument uintptr) {
	signalReceivers.Lock()
	receiver := signalReceivers.receivers[data]
	signalReceivers.Unlock()
	if receiver == nil {
		panic(fmt.Sprintf("a signal arrived for the receiver %d, which no test keeps", data))
	}
	receiver(argument)
}

// loadChanged is the handler of the signal load-changed of a WebKitWebView: it gives the load event to its receiver.
func loadChanged(_, event, data uintptr) uintptr {
	deliver(data, event)
	return 0
}

// realized is the handler of the signal realize of a widget: it calls its receiver.
func realized(_, data uintptr) uintptr {
	deliver(data, 0)
	return 0
}

// loadWebLibraries binds the functions of WebKitGTK, GTK, GObject and the native library that the web view tests call. GTK runs
// already, so the loads return the libraries of the process.
func loadWebLibraries() error {
	libraries := map[string]uintptr{}
	for _, name := range []string{"libwebkit2gtk-4.1.so.0", "libgtk-3.so.0", "libgobject-2.0.so.0", "libsoksak-linux.so"} {
		handle, err := purego.Dlopen(name, purego.RTLD_NOW|purego.RTLD_GLOBAL)
		if err != nil {
			return fmt.Errorf("load %s: %w", name, err)
		}
		libraries[name] = handle
	}
	webkit, gtk := libraries["libwebkit2gtk-4.1.so.0"], libraries["libgtk-3.so.0"]
	gobject, native := libraries["libgobject-2.0.so.0"], libraries["libsoksak-linux.so"]
	purego.RegisterLibFunc(&webkitWebContextNew, webkit, "webkit_web_context_new")
	purego.RegisterLibFunc(&webkitWebViewNewWithContext, webkit, "webkit_web_view_new_with_context")
	purego.RegisterLibFunc(&webkitWebViewLoadHTML, webkit, "webkit_web_view_load_html")
	purego.RegisterLibFunc(&webkitWebViewTerminateWebProcess, webkit, "webkit_web_view_terminate_web_process")
	purego.RegisterLibFunc(&gtkWidgetShow, gtk, "gtk_widget_show")
	purego.RegisterLibFunc(&gtkWidgetSetSizeRequest, gtk, "gtk_widget_set_size_request")
	purego.RegisterLibFunc(&gtkWidgetGetRealized, gtk, "gtk_widget_get_realized")
	purego.RegisterLibFunc(&gtkWidgetGetParentWindow, gtk, "gtk_widget_get_parent_window")
	purego.RegisterLibFunc(&gObjectUnref, gobject, "g_object_unref")
	// The input region that the native library keeps for a GdkWindow (webview_geometry.h): whether a point in the coordinates of
	// the window is in it.
	purego.RegisterLibFunc(&spWindowInputHolds, native, "sp_window_input_holds")
	loadChangedHandler = purego.NewCallback(loadChanged)
	realizeHandler = purego.NewCallback(realized)
	return nil
}

// webContext returns a new WebKitWebContext. The test releases it with releaseWebContext after the windows of its web views were
// destroyed.
func webContext(t *testing.T) uintptr {
	t.Helper()
	if err := webLibraries(); err != nil {
		t.Fatal(err)
	}
	var context uintptr
	onMainThread(func() { context = webkitWebContextNew() })
	return context
}

// releaseWebContext releases context and returns once the web and network processes that WebKit started for it exited.
func releaseWebContext(t *testing.T, context uintptr) {
	t.Helper()
	onMainThread(func() { gObjectUnref(context) })
	if err := waitForChildProcesses(); err != nil {
		t.Fatal(err)
	}
}

// shownWebView creates a WebKitWebView of context in the GtkFixed of window and shows it; the window destroys the web view with
// itself.
func shownWebView(context uintptr, window *testWindow) uintptr {
	var view uintptr
	onMainThread(func() {
		view = webkitWebViewNewWithContext(context)
		gtkContainerAdd(window.fixed, view)
		gtkWidgetShow(view)
	})
	return view
}

// loadPage loads a page into view and returns once WebKit ended the load, so the web process of the view runs.
func loadPage(view uintptr) {
	finished := make(chan struct{})
	var once sync.Once
	data := receive(func(event uintptr) {
		if event == webkitLoadFinished {
			once.Do(func() { close(finished) })
		}
	})
	onMainThread(func() {
		gObjectSignalConnectData(view, "load-changed", loadChangedHandler, data, 0, 0)
		webkitWebViewLoadHTML(view, "<!doctype html><html><body>page</body></html>", nil)
	})
	<-finished
}

// waitRealized returns once GTK realized widget.
func waitRealized(widget uintptr) {
	done := make(chan struct{})
	var once sync.Once
	data := receive(func(uintptr) { once.Do(func() { close(done) }) })
	onMainThread(func() {
		gObjectSignalConnectData(widget, "realize", realizeHandler, data, 0, 0)
		if gtkWidgetGetRealized(widget) != 0 {
			once.Do(func() { close(done) })
		}
	})
	<-done
}

// childProcesses returns the processes whose parent is this process, read from the process table of /proc.
func childProcesses() ([]int, error) {
	own := strconv.Itoa(os.Getpid())
	entries, err := os.ReadDir("/proc")
	if err != nil {
		return nil, fmt.Errorf("/proc cannot be read: %w", err)
	}
	var children []int
	for _, entry := range entries {
		pid, err := strconv.Atoi(entry.Name())
		if err != nil {
			continue
		}
		stat, err := os.ReadFile(filepath.Join("/proc", entry.Name(), "stat"))
		// A process that ended after the read of the folder has no stat file.
		if errors.Is(err, os.ErrNotExist) || errors.Is(err, unix.ESRCH) {
			continue
		}
		if err != nil {
			return nil, err
		}
		end := strings.LastIndexByte(string(stat), ')')
		if end < 0 {
			return nil, fmt.Errorf("/proc/%d/stat holds no name: %s", pid, stat)
		}
		fields := strings.Fields(string(stat[end+1:]))
		if len(fields) < 2 {
			return nil, fmt.Errorf("/proc/%d/stat holds no parent: %s", pid, stat)
		}
		if fields[1] == own {
			children = append(children, pid)
		}
	}
	return children, nil
}

// waitForChildProcesses returns once every child process of this process exited: the web and network processes that WebKit
// started for the web context of a test end once the context is released. A pidfd becomes readable when its process exits and does
// not reap it, so GLib, which started the processes for WebKit, still takes their wait status.
func waitForChildProcesses() error {
	children, err := childProcesses()
	if err != nil {
		return err
	}
	var running []unix.PollFd
	defer func() {
		for _, each := range running {
			unix.Close(int(each.Fd))
		}
	}()
	for _, pid := range children {
		fd, err := unix.PidfdOpen(pid, 0)
		// A process that ended after the read of the table has no pidfd.
		if errors.Is(err, unix.ESRCH) {
			continue
		}
		if err != nil {
			return fmt.Errorf("pidfd_open of the child process %d: %w", pid, err)
		}
		running = append(running, unix.PollFd{Fd: int32(fd), Events: unix.POLLIN})
	}
	for len(running) > 0 {
		if _, err := unix.Poll(running, -1); err != nil {
			if errors.Is(err, unix.EINTR) {
				continue
			}
			return fmt.Errorf("poll of the child processes: %w", err)
		}
		waiting := running[:0]
		for _, each := range running {
			if each.Revents&unix.POLLIN != 0 {
				unix.Close(int(each.Fd))
				continue
			}
			each.Revents = 0
			waiting = append(waiting, each)
		}
		running = waiting
	}
	return nil
}

// endRecord keeps the reasons that a receiver of a process end observation took. The test reads the release of the receiver as the
// cleanup of its record, which runs once the module deleted the receiver and the collector ran.
type endRecord struct {
	reasons chan<- string
}

// endReceiver returns a receiver that gives each reason to reasons and whose release closes released.
func endReceiver(reasons chan<- string, released chan<- struct{}) func(string) {
	record := &endRecord{reasons: reasons}
	runtime.AddCleanup(record, func(released chan<- struct{}) { close(released) }, released)
	return func(reason string) { record.reasons <- reason }
}

// isClosed reports whether channel is closed.
func isClosed(channel <-chan struct{}) bool {
	select {
	case <-channel:
		return true
	default:
		return false
	}
}

// The host gives the visible window overlays of a window to the library, whose window composition then passes the pointer to the
// main web view inside each of them, and refuses the window overlays of a missing window before the library.
// contract: platform.linux.window-overlays-are-given-to-the-library
func TestTheHostGivesTheWindowOverlaysToTheLibrary(t *testing.T) {
	system := current(t)
	context := webContext(t)
	window := shownTestWindow(t, 40, 40)
	view := shownWebView(context, window)
	// The main web view fills the window, as the main web view of a framework window does.
	onMainThread(func() { gtkWidgetSetSizeRequest(view, 320, 200) })
	given := func() error {
		if err := system.SetMainWebview(platform.Window(window.window)); err != nil {
			return err
		}
		main, err := system.MainWebview(platform.Window(window.window))
		if err != nil {
			return err
		}
		if uintptr(main) != view {
			return fmt.Errorf("the registered main web view is %p, want the web view %#x", main, view)
		}
		surface, err := system.CreateSurface(platform.Window(window.window))
		if err != nil {
			return err
		}
		system.SetSurfaceBounds(surface, 20, 30, 100, 60)
		system.SetSurfaceHiddenHandle(surface, false)
		waitRealized(uintptr(surface))
		// The container of the surface hosts fills the GdkWindow that the window composition gives it, whose input region the
		// library sets from the window overlays; the main web view takes the pointer where that region holds no point.
		var layer uintptr
		onMainThread(func() { layer = gtkWidgetGetParentWindow(uintptr(surface)) })
		if layer == 0 {
			return errors.New("the container of the surface hosts has no window")
		}
		inMain := func(x, y int32) (taken bool) {
			onMainThread(func() { taken = !spWindowInputHolds(layer, x, y) })
			return taken
		}
		shown := platform.WindowOverlay{X: 30, Y: 40, W: 20, H: 20, Visible: true}
		hidden := platform.WindowOverlay{X: 70, Y: 40, W: 20, H: 20}
		before := inMain(40, 50)
		if err := system.SetWindowOverlays(platform.Window(window.window), []platform.WindowOverlay{shown, hidden}); err != nil {
			return err
		}
		answers := []bool{inMain(40, 50), inMain(80, 50), inMain(60, 50)}
		if err := system.SetWindowOverlays(platform.Window(window.window), nil); err != nil {
			return err
		}
		ended := inMain(40, 50)
		system.CloseSurface(surface)
		if before {
			return errors.New("the main web view takes the pointer over the surface hosts before any window overlay")
		}
		if !reflect.DeepEqual(answers, []bool{true, false, false}) || ended {
			return fmt.Errorf("the main web view takes the pointer %v in the visible overlay, in the hidden overlay and outside them, "+
				"and %v after the overlays ended; want [true false false] and false", answers, ended)
		}
		return nil
	}()
	refused := system.SetWindowOverlays(0, nil)
	window.destroy()
	releaseWebContext(t, context)
	if given != nil {
		t.Fatal(given)
	}
	if refused == nil || refused.Error() != "cannot set window overlays without a window" {
		t.Fatalf("the window overlays of a missing window answered %v", refused)
	}
}

// The host sends the JavaScript garbage collection request of a web view to the library, and a view that the library refuses, one
// that is no web view, is an error.
// contract: platform.linux.refused-collection-request-is-an-error
func TestTheHostSendsTheCollectionRequestOfAWebView(t *testing.T) {
	system := current(t)
	context := webContext(t)
	window := shownTestWindow(t, 40, 40)
	view := shownWebView(context, window)
	loadPage(view)
	sent := system.CollectGarbage(pointerOf(view))
	refused := system.CollectGarbage(pointerOf(window.window))
	window.destroy()
	releaseWebContext(t, context)
	if sent != nil {
		t.Fatalf("the collection request of a web view answered %v", sent)
	}
	if refused == nil ||
		refused.Error() != "the JavaScript garbage collection request is refused: the application log states the reason" {
		t.Fatalf("a view that is no web view answered %v", refused)
	}
}

// The end of the web process of a web view is delivered to the receiver of its observation with the reason of the library, the end
// of the web view releases the receiver, and a view that is no web view is refused and keeps no receiver.
// contract: platform.linux.web-process-end-is-delivered-to-its-receiver
func TestTheEndOfTheWebProcessIsDeliveredToItsReceiver(t *testing.T) {
	context := webContext(t)
	window := shownTestWindow(t, 40, 40)
	view := shownWebView(context, window)
	loadPage(view)
	reasons := make(chan string, 4)
	released := make(chan struct{})
	observed := hostlinux.ObserveWebviewProcessEnd(pointerOf(view), endReceiver(reasons, released))
	var first string
	if observed == nil {
		onMainThread(func() { webkitWebViewTerminateWebProcess(view) })
		first = <-reasons
	}
	// The receiver is live while the web view lives, so a collection does not release it.
	runtime.GC()
	kept := !isClosed(released)
	refusedReleased := make(chan struct{})
	refused := hostlinux.ObserveWebviewProcessEnd(pointerOf(window.window), endReceiver(make(chan string), refusedReleased))
	window.destroy()
	releaseWebContext(t, context)
	if observed != nil {
		t.Fatal(observed)
	}
	if first != "terminated by the API" || len(reasons) != 0 {
		t.Fatalf("the receiver took the reason %q and %d more, want the one reason \"terminated by the API\"", first, len(reasons))
	}
	if !kept {
		t.Fatal("the receiver was released while the web view lived")
	}
	if refused == nil || refused.Error() != "the end of the web process cannot be observed: the view is no web view" {
		t.Fatalf("a view that is no web view answered %v", refused)
	}
	// The end of the web view and the refusal deleted the receivers, so the collection runs the cleanup of their records.
	runtime.GC()
	<-released
	<-refusedReleased
}
