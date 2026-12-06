//go:build linux

package linux

import (
	"errors"
	"flag"
	"fmt"
	"os"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
	"unsafe"

	"github.com/ebitengine/purego"
	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"
	"golang.org/x/sys/unix"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The Linux layer registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/linux"
)

// windowLimit is the time in which a window of the running application shows its page and reports a change, after which a test fails.
const windowLimit = time.Minute

// TestMain runs the tests inside a running Wails application, whose windows the layer of Linux observes through the native library,
// as Run of the adapter runs it: with the run loop and the worker query of the main-thread protocol that the layer registered. A run
// that only lists the tests runs no application. The application does not quit when the last window of a test closes, because
// Wails ends the process at the quit, which ends the tests that follow. Run of Wails does not return on Linux: after the quit, Wails
// shuts its services down and ends the process with the status of its main loop, so PostShutdown, which Wails calls just before
// that end, ends the process with the status of the tests.
func TestMain(m *testing.M) {
	flag.Parse()
	if flag.Lookup("test.list").Value.String() != "" {
		os.Exit(m.Run())
	}
	// The tests open and close their windows one after another, so the application keeps running after the last window of a
	// test closed, which would end it otherwise.
	linux := adapterplatform.LinuxOptions()
	linux.DisableQuitOnLastWindowClosed = true
	var code atomic.Int32
	code.Store(1)
	app := application.New(application.Options{
		Name: "soksak-linux-layer-test", Linux: linux, PostShutdown: func() { os.Exit(int(code.Load())) },
	})
	app.Event.OnApplicationEvent(events.Common.ApplicationStarted, func(*application.ApplicationEvent) {
		go func() {
			result := int32(m.Run())
			if err := endWebProcesses(); err != nil {
				fmt.Fprintln(os.Stderr, "the end of the web processes of the tests failed:", err)
				result = 1
			}
			code.Store(result)
			app.Quit()
		}()
	})
	err := app.Run()
	fmt.Fprintln(os.Stderr, "the application of the tests returned from its run:", err)
	os.Exit(1)
}

// endWebProcesses ends the child processes of the test process, which WebKit started for the web views of its windows, and returns
// once each has exited. Wails builds each web view in the default web context of WebKitGTK, which the process never releases, so
// the web and network processes of that context end only when their connection closes after the exit of the test process, and the
// test runner finds them running in the group of the test at that exit. A pidfd names the process that the table named, so the
// signal reaches no process that took its id after an exit; the poll of the pidfd does not reap the process, so GLib, which
// started it for WebKit, still takes its wait status.
func endWebProcesses() error {
	children, err := testplatform.ChildProcesses()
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
		// A process that exited after its pidfd opened takes no signal, and its pidfd is readable.
		if err := unix.PidfdSendSignal(fd, unix.SIGTERM, nil, 0); err != nil && !errors.Is(err, unix.ESRCH) {
			return fmt.Errorf("SIGTERM to the child process %d: %w", pid, err)
		}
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

// openWindow opens a window of the running application that shows a page, and closes it when the test ends.
func openWindow(t *testing.T, name string, hidden bool) *application.WebviewWindow {
	t.Helper()
	window := application.Get().Window.NewWithOptions(application.WebviewWindowOptions{
		Name: name, Title: name, Width: 320, Height: 240, Hidden: hidden, HTML: "<p>" + name + "</p>",
	})
	t.Cleanup(window.Close)
	return window
}

// awaitSignal waits for the signal of what, or fails the test after windowLimit.
func awaitSignal(t *testing.T, signal <-chan struct{}, what string) {
	t.Helper()
	select {
	case <-signal:
	case <-time.After(windowLimit):
		t.Fatalf("%s did not happen within %v", what, windowLimit)
	}
}

// webkitTerminateWebProcess is webkit_web_view_terminate_web_process, which ends the web process of a web view as the system
// ends it.
var webkitTerminateWebProcess = sync.OnceValues(func() (func(webview unsafe.Pointer), error) {
	library, err := purego.Dlopen("libwebkit2gtk-4.1.so.0", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		return nil, err
	}
	address, err := purego.Dlsym(library, "webkit_web_view_terminate_web_process")
	if err != nil {
		return nil, err
	}
	var terminate func(webview unsafe.Pointer)
	// The call goes through the handoff of the main-thread protocol to the main thread, where GTK runs.
	purego.RegisterFuncHandoff(&terminate, address)
	return terminate, nil
})

// The end of the web process of the main web view of a running window is logged with its reason and reaches the listener, and the
// layer loads the page again.
// contract: wailsv3.linux.page-process-end-is-observed-through-the-library
func TestTheEndOfTheWebProcessOfAWindowReachesItsListener(t *testing.T) {
	records, await := support.CaptureLogAwait(t)
	terminate, err := webkitTerminateWebProcess()
	if err != nil {
		t.Fatal(err)
	}
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	window := openWindow(t, "page-process-end", false)
	loaded := make(chan struct{}, 4)
	window.OnWindowEvent(events.Linux.WindowLoadFinished, func(*application.WindowEvent) { loaded <- struct{}{} })
	ended := make(chan struct{}, 1)
	layer.WatchPageProcessEnd(window, func() { ended <- struct{}{} })
	awaitSignal(t, loaded, "the load of the page")
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var webview unsafe.Pointer
	application.InvokeSync(func() { webview, err = system.MainWebview(platform.Window(uintptr(window.NativeWindow()))) })
	if err != nil {
		t.Fatal(err)
	}
	application.InvokeSync(func() { terminate(webview) })
	awaitSignal(t, ended, "the end of the web process")
	awaitSignal(t, loaded, "the load of the page after the end of its process")
	if text := await("page-process-end: page process ended: "); !strings.Contains(text, "terminated by the API") {
		t.Fatalf("the records name no reason of the end:\n%s", text)
	}
	if text := records(); strings.Contains(text, "error host web view process") {
		t.Fatalf("the observation logged an error:\n%s", text)
	}
}
