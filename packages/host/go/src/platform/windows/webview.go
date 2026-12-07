//go:build windows

package windows

import (
	"errors"
	"fmt"
	"sync"
	"syscall"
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
	// marked is the marked text that the last step of input.text left in the page, empty without a composition.
	marked string
	// failed is the handler of ProcessFailed, and failedToken its subscription.
	failed      uintptr
	failedToken int64
	// loads is the handler of NavigationCompleted, and loadsToken its subscription. loaded tells whether the first navigation of the
	// web view completed, and revealPending whether RevealAfterLoad cloaked the window until then; webviewsMu guards both.
	loads         uintptr
	loadsToken    int64
	loaded        bool
	revealPending bool
	// messages is the handler of WebMessageReceived, and messagesToken its subscription. drawn holds the tickets whose drawing notice
	// arrived before their wait, and drawnWaits the waits of the tickets whose notice has not arrived; webviewsMu guards both.
	messages      uintptr
	messagesToken int64
	drawn         map[uint64]bool
	drawnWaits    map[uint64][]func(error)
	// present waits for the presentation of the main page: afterPresentation of the web view.
	present func(done func(error)) error
}

var (
	webviewsMu sync.Mutex
	webviews   = map[uintptr]*nativeWebview{}
)

var _ platform.WebviewHolder = implementation{}

// SetWebview makes a WebView2 the one that takes the input and the capture of the window, whose handle is the HWND. core is its
// ICoreWebView2 and controller its ICoreWebView2Controller, which this package holds until EndWebview. ended runs on the UI thread when the
// process of its page ended (processFailureOf). Call it on the UI thread.
func (implementation) SetWebview(window platform.Window, core, controller unsafe.Pointer, ended func()) error {
	if window == 0 || core == nil || controller == nil || ended == nil {
		return errors.New("a web view needs its window, its ICoreWebView2, its controller and the function of the end of its page")
	}
	if err := startUIThread(); err != nil {
		return err
	}
	view := &nativeWebview{window: uintptr(window), core: uintptr(core), controller: uintptr(controller), controllerPointer: controller}
	view.queue = inputQueue{send: view.callDevTools, after: afterOnUIThread}
	view.present = view.afterPresentation
	comCall(view.core, slotAddRef)
	comCall(view.controller, slotAddRef)
	if err := view.watchProcessFailures(ended); err != nil {
		view.release()
		return err
	}
	// The framework sets the web view in the step that creates it, so the subscription precedes the first completion, which WebView2
	// raises in a later turn of the message loop.
	if err := view.watchLoads(); err != nil {
		view.release()
		return err
	}
	if err := view.watchMessages(); err != nil {
		view.release()
		return err
	}
	webviewsMu.Lock()
	previous := webviews[view.window]
	webviews[view.window] = view
	webviewsMu.Unlock()
	if previous != nil {
		forgetVirtualKey(&previous.queue)
		previous.release()
	}
	return nil
}

// EndWebview ends the WebView2 of the window. Call it on the UI thread.
func (implementation) EndWebview(window platform.Window) {
	webviewsMu.Lock()
	view := webviews[uintptr(window)]
	delete(webviews, uintptr(window))
	webviewsMu.Unlock()
	if view != nil {
		forgetVirtualKey(&view.queue)
		view.release()
	}
}

func (v *nativeWebview) release() {
	v.endDrawnWaits()
	if v.messages != 0 {
		comCall(v.core, webviewRemoveWebMessageReceived, uintptr(v.messagesToken))
		comCall(v.messages, slotRelease)
	}
	if v.loads != 0 {
		comCall(v.core, webviewRemoveNavigationCompleted, uintptr(v.loadsToken))
		comCall(v.loads, slotRelease)
	}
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
			logError("web view process", fmt.Sprintf("window %#x: %v", window, resultError("ProcessFailedKind", result)))
			return
		}
		switch processFailureOf(kind) {
		case pageEnded:
			ended()
		case pageStays:
			logInfo("web view process", fmt.Sprintf("window %#x: process failure %d", window, kind))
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

// watchLoads subscribes to the completed navigations of the web view, which WebView2 raises on the UI thread after a load ended, also
// after a load that failed.
func (v *nativeWebview) watchLoads() error {
	handler := newHandler(handlerVtables().valued, func(_, _ uintptr) { v.loadEnded() })
	var token int64
	if result := comCall(v.core, webviewAddNavigationCompleted, handler, uintptr(unsafe.Pointer(&token))); failedResult(result) {
		comCall(handler, slotRelease)
		return resultError("add_NavigationCompleted", result)
	}
	v.loads, v.loadsToken = handler, token
	return nil
}

// loadEnded records the end of a load of the web view and ends the cloak of a reveal that waits for the first one.
func (v *nativeWebview) loadEnded() {
	webviewsMu.Lock()
	v.loaded = true
	pending := v.revealPending
	v.revealPending = false
	webviewsMu.Unlock()
	if !pending {
		return
	}
	if err := setCloaked(v.window, false); err != nil {
		logError("window reveal", fmt.Sprintf("window %#x: %v", v.window, err))
	}
}

// RevealAfterLoad cloaks the window until the first navigation of its main web view completed, and ends the cloak then; the window
// shows its page while the WebView2 drew it. The caller shows the window after this call, which counts as shown while cloaked. A load
// that ended before the call reveals the window at once, and a call while a reveal waits changes nothing. Call it on the UI thread.
func (implementation) RevealAfterLoad(window platform.Window) error {
	view, err := mainWebviewOf(window)
	if err != nil {
		return fmt.Errorf("window reveal: %w", err)
	}
	webviewsMu.Lock()
	defer webviewsMu.Unlock()
	if view.loaded || view.revealPending {
		return nil
	}
	if err := setCloaked(view.window, true); err != nil {
		return fmt.Errorf("window reveal: %w", err)
	}
	view.revealPending = true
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

// The native view of a window is a child window of the class nativeViewClass, which the framework puts in the window under its
// content (docs/spec/native-surfaces.md#surface-host-container). It answers a hit test with HTTRANSPARENT, so the system gives the
// pointer to the window under it in the same thread, the content of the framework, wherever no window inside the native view takes
// it.
const nativeViewClass = "soksak-native-view"

const (
	wmNcHitTest    = 0x0084
	htTransparent  = ^uintptr(0) // HTTRANSPARENT, -1
	wsChild        = 0x40000000
	wsClipChildren = 0x02000000
	wsClipSiblings = 0x04000000
)

// nativeViews holds the native view of each window that asked for one.
var nativeViews = struct {
	sync.Mutex
	of map[uintptr]uintptr
}{of: map[uintptr]uintptr{}}

// registerNativeViewClass registers the class of the native views once.
var registerNativeViewClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(nativeViewClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(nativeViewProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", nativeViewClass, err)
	}
	return nil
})

func nativeViewProc(window, message, wParam, lParam uintptr) uintptr {
	if message == wmNcHitTest {
		return htTransparent
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// NativeView returns the native view of window, a hidden child window of it that the framework moves into its content and shows.
// Each call for one window returns the same view while the view is a window inside window, also after the framework moved it into
// a child window of window. A view that cannot be made is recorded with its cause and answered as nil, which the
// framework refuses. Call it on the UI thread, whose message loop runs the window.
func (implementation) NativeView(window platform.Window) unsafe.Pointer {
	view, err := nativeViewOf(uintptr(window))
	if err != nil {
		logError("native view", fmt.Sprintf("window %#x: %v", uintptr(window), err))
		return nil
	}
	// A window handle is an integer that the system gives, not an address, and the interface carries it as a pointer. It passes
	// through memory, because no conversion of an integer to a pointer is valid, and no handle is an address of the Go heap.
	return *(*unsafe.Pointer)(unsafe.Pointer(&view))
}

func nativeViewOf(window uintptr) (uintptr, error) {
	// default: IsWindow sets no error that GetLastError reads, so its value is the whole answer.
	if valid, _, _ := procIsWindow.Call(window); valid == 0 {
		return 0, errors.New("the handle names no window")
	}
	nativeViews.Lock()
	defer nativeViews.Unlock()
	if view := knownNativeView(window); view != 0 {
		return view, nil
	}
	if err := registerNativeViewClass(); err != nil {
		return 0, err
	}
	name, err := sys.UTF16PtrFromString(nativeViewClass)
	if err != nil {
		return 0, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return 0, fmt.Errorf("module: %w", err)
	}
	view, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(name)), 0, wsChild|wsClipChildren|wsClipSiblings, 0, 0, 0, 0,
		window, 0, instance, 0)
	if view == 0 {
		return 0, fmt.Errorf("creation: %w", err)
	}
	nativeViews.of[window] = view
	return view, nil
}

// knownNativeView returns the native view that window has, or 0 when it has none: a view that was destroyed with its window, or a
// handle that the system gave again to a window inside another window, is not the view of window and is forgotten. Call it with
// nativeViews locked.
func knownNativeView(window uintptr) uintptr {
	view := nativeViews.of[window]
	if view == 0 {
		return 0
	}
	// default: IsWindow and GetAncestor set no error that GetLastError reads, so their values are the whole answer.
	if valid, _, _ := procIsWindow.Call(view); valid != 0 {
		// default: GetAncestor of a window answers its root, and its error holds nothing.
		if root, _, _ := procGetAncestor.Call(view, gaRoot); root == window {
			return view
		}
	}
	delete(nativeViews.of, window)
	return 0
}
