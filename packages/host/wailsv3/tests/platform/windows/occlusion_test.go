//go:build windows

package windows

import (
	"flag"
	"fmt"
	"os"
	"runtime"
	"strings"
	"testing"
	"time"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	"github.com/soksak-app/core/packages/host/go/tests/support"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// windowLimit is the time in which a window of the running application reports a change, after which a test fails.
const windowLimit = time.Minute

// An init function runs on the main thread, and the lock keeps the main goroutine there, so TestMain runs the application on the
// main thread as the host does.
func init() { runtime.LockOSThread() }

// TestMain runs the tests inside a running Wails application, because the Windows layer observes the occlusion of a window through
// the WinEvent hooks of the Go Windows module, which the message loop of the main thread delivers. The tests start when the
// application started, and the process ends with their status. A run that only lists the tests runs no application. The
// application does not quit when the last window of a test closes, because Wails ends the process at the quit, which ends the tests
// that follow. WebviewReady keeps the WebView2 of each window for the tests that take it (webviewReady).
func TestMain(m *testing.M) {
	flag.Parse()
	if flag.Lookup("test.list").Value.String() != "" {
		os.Exit(m.Run())
	}
	app := application.New(application.Options{
		Name:    "soksak-windows-layer-test",
		Windows: application.WindowsOptions{DisableQuitOnLastWindowClosed: true, WebviewReady: webviewReady},
	})
	app.Event.OnApplicationEvent(events.Windows.ApplicationStarted, func(*application.ApplicationEvent) {
		go func() { os.Exit(m.Run()) }()
	})
	if err := app.Run(); err != nil {
		fmt.Fprintln(os.Stderr, "the application did not run:", err)
		os.Exit(1)
	}
	fmt.Fprintln(os.Stderr, "the application ended before the tests ended")
	os.Exit(1)
}

// openWindow opens a window of the running application with a page that shows its name, hidden when hidden is set, and closes it at
// the end of the test.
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

// Wails sends WindowShow and WindowHide on Windows at WM_SHOWWINDOW alone, so the layer observes whether the window is on the screen
// through the Go Windows module: each listener of a window hears the show and the restore of the window as the change to visible, and
// its minimize and its hide as the change to covered, through one observation of the window.
// contract: wailsv3.windows.occlusion-is-observed-through-the-host
func TestEachListenerOfAWindowHearsItsShowMinimizeRestoreAndHide(t *testing.T) {
	records := support.CaptureLog(t)
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	window := openWindow(t, "occlusion", true)
	visible, covered := make(chan struct{}, 4), make(chan struct{}, 4)
	otherVisible, otherCovered := make(chan struct{}, 4), make(chan struct{}, 4)
	layer.WatchOcclusion(window, true, func() { visible <- struct{}{} })
	layer.WatchOcclusion(window, false, func() { covered <- struct{}{} })
	layer.WatchOcclusion(window, true, func() { otherVisible <- struct{}{} })
	layer.WatchOcclusion(window, false, func() { otherCovered <- struct{}{} })
	window.Show()
	awaitSignal(t, visible, "the change to visible of the first listener at the show")
	awaitSignal(t, otherVisible, "the change to visible of the second listener at the show")
	window.Minimise()
	awaitSignal(t, covered, "the change to covered of the first listener at the minimize")
	awaitSignal(t, otherCovered, "the change to covered of the second listener at the minimize")
	window.Restore()
	awaitSignal(t, visible, "the change to visible of the first listener at the restore")
	awaitSignal(t, otherVisible, "the change to visible of the second listener at the restore")
	window.Hide()
	awaitSignal(t, covered, "the change to covered of the first listener at the hide")
	awaitSignal(t, otherCovered, "the change to covered of the second listener at the hide")
	if text := records(); strings.Contains(text, "error host window occlusion") {
		t.Fatalf("the observation logged a failure:\n%s", text)
	}
}
