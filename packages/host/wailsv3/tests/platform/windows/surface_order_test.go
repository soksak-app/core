//go:build windows

package windows

import (
	"strings"
	"sync"
	"testing"
	"unsafe"

	"github.com/wailsapp/wails/v3/pkg/application"
	"golang.org/x/sys/windows"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// readyWebview is the ICoreWebView2 and the ICoreWebView2Controller that Wails set up for a window.
type readyWebview struct{ core, controller unsafe.Pointer }

// readyWebviews holds a channel for the WebView2 of each window of the running application by the handle of the window: WebviewReady
// fills it on the UI thread, and a test takes it, in either order.
var readyWebviews = struct {
	sync.Mutex
	of map[uintptr]chan readyWebview
}{of: map[uintptr]chan readyWebview{}}

// readyChannel returns the channel of the WebView2 of window, which it creates on the first call.
func readyChannel(window uintptr) chan readyWebview {
	readyWebviews.Lock()
	defer readyWebviews.Unlock()
	ready := readyWebviews.of[window]
	if ready == nil {
		ready = make(chan readyWebview, 1)
		readyWebviews.of[window] = ready
	}
	return ready
}

// webviewReady keeps the WebView2 that Wails set up for window, which WebviewReady of the application gives on the UI thread. A window
// of a test that takes no WebView2 leaves its first WebView2 in its channel; a later rebuild of the controller is not taken.
func webviewReady(window uintptr, core, controller unsafe.Pointer) {
	select {
	case readyChannel(window) <- readyWebview{core: core, controller: controller}:
	default:
	}
}

var (
	user32        = windows.NewLazySystemDLL("user32.dll")
	procGetWindow = user32.NewProc("GetWindow")
)

const (
	gwHwndNext = 2
	gwChild    = 5
)

// childrenFromTop returns the child windows of parent from the top of their order.
func childrenFromTop(parent uintptr) []uintptr {
	var children []uintptr
	// default: GetWindow answers 0 for a window without a child and after the last child window, which ends the walk.
	child, _, _ := procGetWindow.Call(parent, gwChild)
	for child != 0 {
		children = append(children, child)
		// default: as above.
		child, _, _ = procGetWindow.Call(child, gwHwndNext)
	}
	return children
}

// The surface hosts of the Go host library lie above every other child window of a Wails window, among them the window of its
// WebView2, which Wails creates before the host; a resize, a dark appearance, a focus of the window or a move of the keyboard to the
// workbench raises no window of Wails or of WebView2 over them (docs/spec/native-surfaces.md#surface-hosts-on-windows). Each order is
// read after the next presentation of the main page, which the browser process of WebView2 makes after it took the change; the first
// presentation wait starts after the commit of the page, because the wait evaluates in the page.
// contract: wailsv3.windows.surface-hosts-stay-above-the-web-view
func TestTheSurfaceHostsStayAboveTheWebView2OfAWailsWindow(t *testing.T) {
	records := support.CaptureLog(t)
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	holder, ok := system.(platform.WebviewHolder)
	if !ok {
		t.Fatal("the platform takes no web view of a window")
	}
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	// The listener of the commit of the page is registered before the window runs, so the commit of its first page reaches it.
	window := application.NewWindow(application.WebviewWindowOptions{
		Name: "surface order", Title: "surface order", Width: 320, Height: 240, HTML: "<p>surface order</p>",
	})
	committed := make(chan struct{})
	var commit sync.Once
	window.OnWindowEvent(layer.PageCommitEvent(), func(*application.WindowEvent) { commit.Do(func() { close(committed) }) })
	application.Get().Window.Add(window)
	window.Run()
	t.Cleanup(window.Close)
	<-committed
	handle := platform.Window(uintptr(window.NativeWindow()))
	ready := <-readyChannel(uintptr(handle))
	var surface unsafe.Pointer
	err = application.InvokeSyncWithError(func() error {
		if err := holder.SetWebview(handle, ready.core, ready.controller, func() {}); err != nil {
			return err
		}
		if err := system.SetMainWebview(handle); err != nil {
			return err
		}
		created, err := system.CreateSurface(handle)
		if err != nil {
			return err
		}
		surface = created
		system.SetSurfaceHiddenHandle(surface, false)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		application.InvokeSync(func() {
			system.CloseSurface(surface)
			holder.EndWebview(handle)
		})
	})
	host := uintptr(surface)
	requireAbove := func(step string) {
		t.Helper()
		presented := make(chan struct{})
		if err := application.InvokeSyncWithError(func() error {
			return system.AfterPresentation(handle, func() { close(presented) })
		}); err != nil {
			t.Fatalf("after %s the presentation wait was refused: %v", step, err)
		}
		<-presented
		order := application.InvokeSyncWithResult(func() []uintptr { return childrenFromTop(uintptr(handle)) })
		if len(order) < 2 || order[0] != host {
			t.Fatalf("after %s the order of the child windows from the top is %#x: the surface host %#x is not above the window of the web view", step, order, host)
		}
	}
	requireAbove("the creation")
	window.SetSize(480, 360)
	requireAbove("a resize")
	if err := application.InvokeSyncWithError(func() error { return system.ConfigureMainWindow(handle, true) }); err != nil {
		t.Fatal(err)
	}
	requireAbove("the dark appearance")
	window.Focus()
	requireAbove("the focus of the window")
	application.InvokeSync(func() { system.FocusWorkbench(handle) })
	requireAbove("the keyboard of the workbench")
	if text := records(); strings.Contains(text, "error ") {
		t.Fatalf("the steps logged a failure:\n%s", text)
	}
}
