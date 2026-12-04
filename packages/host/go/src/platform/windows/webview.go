//go:build windows

package windows

import (
	"errors"
	"fmt"
	"os"
	"sync"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

// nativeWebview is the WebView2 of a window that takes the input of the window.
type nativeWebview struct {
	window, core, controller uintptr
	// controllerPointer is controller as the pointer that MainWebview returns, and main tells whether SetMainWebview registered the web
	// view as the main web view of its window.
	controllerPointer unsafe.Pointer
	main              bool
	presses           pressState
	queue             inputQueue
	// failed is the handler of ProcessFailed, and failedToken its subscription.
	failed      uintptr
	failedToken int64
}

var (
	webviewsMu sync.Mutex
	webviews   = map[uintptr]*nativeWebview{}
)

// SetWebview makes a WebView2 the one that takes the input and the capture of the window, whose handle is the HWND. core is its
// ICoreWebView2 and controller its ICoreWebView2Controller, which this package holds until EndWebview. ended runs on the UI thread when the
// process of its page ended (processFailureOf). Call it on the UI thread.
func SetWebview(window platform.Window, core, controller unsafe.Pointer, ended func()) error {
	if window == 0 || core == nil || controller == nil || ended == nil {
		return errors.New("a web view needs its window, its ICoreWebView2, its controller and the function of the end of its page")
	}
	if err := startUIThread(); err != nil {
		return err
	}
	view := &nativeWebview{window: uintptr(window), core: uintptr(core), controller: uintptr(controller), controllerPointer: controller}
	view.queue = inputQueue{send: view.callDevTools, after: afterOnUIThread}
	comCall(view.core, slotAddRef)
	comCall(view.controller, slotAddRef)
	if err := view.watchProcessFailures(ended); err != nil {
		view.release()
		return err
	}
	webviewsMu.Lock()
	previous := webviews[view.window]
	webviews[view.window] = view
	webviewsMu.Unlock()
	if previous != nil {
		previous.release()
	}
	return nil
}

// EndWebview ends the WebView2 of the window. Call it on the UI thread.
func EndWebview(window platform.Window) {
	webviewsMu.Lock()
	view := webviews[uintptr(window)]
	delete(webviews, uintptr(window))
	webviewsMu.Unlock()
	if view != nil {
		view.release()
	}
}

func (v *nativeWebview) release() {
	if v.failed != 0 {
		comCall(v.core, webviewRemoveProcessFailed, uintptr(v.failedToken))
		comCall(v.failed, slotRelease)
	}
	comCall(v.controller, slotRelease)
	comCall(v.core, slotRelease)
}

// watchProcessFailures subscribes to the process failures of the web view, which WebView2 raises on the UI thread.
func (v *nativeWebview) watchProcessFailures(ended func()) error {
	window := v.window
	handler := newHandler(handlerVtables().valued, func(_, args uintptr) {
		var kind int32
		if result := comCall(args, processFailedArgsGetKind, uintptr(unsafe.Pointer(&kind))); failedResult(result) {
			fmt.Fprintf(os.Stderr, "web view process: window %#x: %v\n", window, resultError("ProcessFailedKind", result))
			return
		}
		switch processFailureOf(kind) {
		case pageEnded:
			ended()
		case pageStays:
			fmt.Fprintf(os.Stderr, "web view process: window %#x: process failure %d\n", window, kind)
		}
	})
	var token int64
	if result := comCall(v.core, webviewAddProcessFailed, handler, uintptr(unsafe.Pointer(&token))); failedResult(result) {
		comCall(handler, slotRelease)
		return resultError("add_ProcessFailed", result)
	}
	v.failed, v.failedToken = handler, token
	return nil
}

// webviewOf returns the WebView2 of the window.
func webviewOf(window uintptr) (*nativeWebview, error) {
	webviewsMu.Lock()
	defer webviewsMu.Unlock()
	view := webviews[window]
	if view == nil {
		return nil, fmt.Errorf("the window %#x has no web view", window)
	}
	return view, nil
}

// The interfaces that ConfigureMainWindow asks the web view for (WebView2.h).
var (
	iidController2 = sys.GUID{Data1: 0xc979903e, Data2: 0xd4ca, Data3: 0x4228, Data4: [8]byte{0x92, 0xeb, 0x47, 0xee, 0x3f, 0xa9, 0x6e, 0xab}}
	iidWebview13   = sys.GUID{Data1: 0xf75f09a8, Data2: 0x667e, Data3: 0x4983, Data4: [8]byte{0x88, 0xd6, 0xc8, 0x77, 0x3f, 0x31, 0x5e, 0x84}}
)

// The values of COREWEBVIEW2_PREFERRED_COLOR_SCHEME.
const (
	colorSchemeLight = 1
	colorSchemeDark  = 2
)

// errNoMainWebview is the failure of an operation on the main web view of a window that has none.
var errNoMainWebview = errors.New("the window has no registered main web view")

// SetMainWebview registers the web view that the framework set for the window with SetWebview as its main web view, which takes the
// input, the capture and the end of its page through SetWebview. A second registration changes nothing. Call it on the UI thread.
func (implementation) SetMainWebview(window platform.Window) error {
	webviewsMu.Lock()
	defer webviewsMu.Unlock()
	view := webviews[uintptr(window)]
	if view == nil {
		return fmt.Errorf("the main web view was not registered: the framework set no web view of the window %#x", uintptr(window))
	}
	view.main = true
	return nil
}

// mainWebviewOf returns the registered main web view of the window.
func mainWebviewOf(window platform.Window) (*nativeWebview, error) {
	webviewsMu.Lock()
	defer webviewsMu.Unlock()
	view := webviews[uintptr(window)]
	if view == nil || !view.main {
		return nil, errNoMainWebview
	}
	return view, nil
}

// MainWebview returns the ICoreWebView2Controller of the main web view of the window, the identity of a web view on Windows.
func (implementation) MainWebview(window platform.Window) (unsafe.Pointer, error) {
	view, err := mainWebviewOf(window)
	if err != nil {
		return nil, err
	}
	return view.controllerPointer, nil
}

// ConfigureMainWindow makes the background of the main web view of the window transparent and fits the window to the appearance: the
// caption of the window through the desktop window manager, and prefers-color-scheme of its pages through the profile of the web view,
// as the appearance of the window decides both on the other systems. Call it on the UI thread.
func (implementation) ConfigureMainWindow(window platform.Window, dark bool) error {
	view, err := mainWebviewOf(window)
	if err != nil {
		return err
	}
	if err := view.setTransparentBackground(); err != nil {
		return err
	}
	if err := setDarkCaption(uintptr(window), dark); err != nil {
		return err
	}
	scheme := uintptr(colorSchemeLight)
	if dark {
		scheme = colorSchemeDark
	}
	return view.setColorScheme(scheme)
}

// queryInterface asks object for the interface iid and returns it with one reference, which the caller releases.
func queryInterface(object uintptr, iid *sys.GUID, name string) (uintptr, error) {
	var asked uintptr
	if result := comCall(object, slotQueryInterface, uintptr(unsafe.Pointer(iid)), uintptr(unsafe.Pointer(&asked))); failedResult(result) {
		return 0, resultError(name, result)
	}
	return asked, nil
}

// setTransparentBackground sets the default background color of the web view to transparent, so the window shows the page alone.
func (v *nativeWebview) setTransparentBackground() error {
	controller, err := queryInterface(v.controller, &iidController2, "ICoreWebView2Controller2")
	if err != nil {
		return err
	}
	defer comCall(controller, slotRelease)
	// COREWEBVIEW2_COLOR is four bytes A, R, G and B passed by value; all zero is transparent.
	if result := comCall(controller, controller2PutDefaultBackgroundColor, 0); failedResult(result) {
		return resultError("put_DefaultBackgroundColor", result)
	}
	return nil
}

// setColorScheme sets prefers-color-scheme of the pages of the profile of the web view.
func (v *nativeWebview) setColorScheme(scheme uintptr) error {
	core, err := queryInterface(v.core, &iidWebview13, "ICoreWebView2_13")
	if err != nil {
		return err
	}
	defer comCall(core, slotRelease)
	var profile uintptr
	if result := comCall(core, webview13GetProfile, uintptr(unsafe.Pointer(&profile))); failedResult(result) {
		return resultError("get_Profile", result)
	}
	defer comCall(profile, slotRelease)
	if result := comCall(profile, profilePutPreferredColorScheme, scheme); failedResult(result) {
		return resultError("put_PreferredColorScheme", result)
	}
	return nil
}

// callDevTools starts a call of the DevTools protocol. complete runs on the UI thread.
func (v *nativeWebview) callDevTools(call devToolsCall, complete func(error)) error {
	method, err := sys.UTF16PtrFromString(call.method)
	if err != nil {
		return err
	}
	params, err := sys.UTF16PtrFromString(call.params)
	if err != nil {
		return err
	}
	handler := newHandler(handlerVtables().valued, func(result, _ uintptr) {
		if failedResult(result) {
			complete(resultError(call.method, result))
			return
		}
		complete(nil)
	})
	defer comCall(handler, slotRelease)
	if result := comCall(v.core, webviewCallDevToolsProtocolMethod, uintptr(unsafe.Pointer(method)), uintptr(unsafe.Pointer(params)), handler); failedResult(result) {
		return resultError(call.method, result)
	}
	return nil
}
