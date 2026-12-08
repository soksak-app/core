//go:build windows

package windows

import (
	"errors"
	"fmt"
	"math"
	"net/url"
	"os"
	"runtime"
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
	// pressView is the container of the native web view that received the open presses of the window, 0 for this web view.
	pressView uintptr
	queue     inputQueue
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
	// revealWaits are the settled waits that wait for the reveal; they run on the UI thread when it ended or the web view ended.
	revealWaits []func(error)
	// messages is the handler of WebMessageReceived, and messagesToken its subscription. drawn holds the tickets whose drawing notice
	// arrived before their wait, and drawnWaits the waits of the tickets whose notice has not arrived; webviewsMu guards both.
	messages      uintptr
	messagesToken int64
	drawn         map[uint64]bool
	drawnWaits    map[uint64][]func(error)
	// present waits for the presentation of the main page: afterPresentation of the web view.
	present func(done func(error)) error
	// environment is the ICoreWebView2Environment8 of the web view, processes the handler of its ProcessInfosChanged and
	// processesToken its subscription. pageProcess is the renderer process that runs the main frame of the web view, 0 before one
	// runs it, and pageReads counts the reads of it that started, so the answer of an earlier read does not replace the answer of a
	// later one; webviewsMu guards both.
	environment    uintptr
	processes      uintptr
	processesToken int64
	pageProcess    uint32
	pageReads      uint64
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
	if err := view.watchProcesses(); err != nil {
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
	webviewsMu.Lock()
	reveals := v.revealWaits
	v.revealWaits = nil
	webviewsMu.Unlock()
	for _, wait := range reveals {
		wait(errors.New("window reveal: the web view ended before its window was revealed"))
	}
	if v.processes != 0 {
		comCall(v.environment, environment8RemoveProcessInfosChanged, uintptr(v.processesToken))
		comCall(v.processes, slotRelease)
		v.processes = 0
	}
	if v.environment != 0 {
		comCall(v.environment, slotRelease)
		v.environment = 0
	}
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
	handler := newHandler(handlerVtables().valued, func(_, _ uintptr) {
		v.loadEnded()
		v.readPageProcess()
	})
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
	waits := v.revealWaits
	v.revealWaits = nil
	webviewsMu.Unlock()
	if !pending {
		return
	}
	err := setCloaked(v.window, false)
	if err != nil {
		logError("window reveal", fmt.Sprintf("window %#x: %v", v.window, err))
		err = fmt.Errorf("window reveal: %w", err)
	}
	for _, wait := range waits {
		wait(err)
	}
}

// afterReveal calls revealed on the UI thread when the reveal of window that waits for the first load of its main page ended, and
// answers false when no reveal waits. A web view that ends first ends the wait with its failure. Call it on the UI thread.
func afterReveal(window uintptr, revealed func(error)) bool {
	view, err := mainWebviewOf(platform.Window(window))
	if err != nil {
		return false
	}
	webviewsMu.Lock()
	defer webviewsMu.Unlock()
	if !view.revealPending {
		return false
	}
	view.revealWaits = append(view.revealWaits, revealed)
	return true
}

// The interfaces that the page process of a web view asks for (WebView2.h).
var (
	iidWebview2      = sys.GUID{Data1: 0x9e8f0cf8, Data2: 0xe670, Data3: 0x4b5e, Data4: [8]byte{0xb2, 0xbc, 0x73, 0xe0, 0x61, 0xe3, 0x18, 0x4c}}
	iidWebview20     = sys.GUID{Data1: 0xb4bc1926, Data2: 0x7305, Data3: 0x11ee, Data4: [8]byte{0xb9, 0x62, 0x02, 0x42, 0xac, 0x12, 0x00, 0x02}}
	iidEnvironment8  = sys.GUID{Data1: 0xd6eb91dd, Data2: 0xc3d2, Data3: 0x45e5, Data4: [8]byte{0xbd, 0x29, 0x6d, 0xc2, 0xbc, 0x4d, 0xe9, 0xcf}}
	iidEnvironment13 = sys.GUID{Data1: 0xaf641f58, Data2: 0x72b2, Data3: 0x11ee, Data4: [8]byte{0xb9, 0x62, 0x02, 0x42, 0xac, 0x12, 0x00, 0x02}}
	iidFrameInfo2    = sys.GUID{Data1: 0x56f85cfa, Data2: 0x72c4, Data3: 0x11ee, Data4: [8]byte{0xb9, 0x62, 0x02, 0x42, 0xac, 0x12, 0x00, 0x02}}
)

// watchProcesses subscribes to the changes of the processes of the WebView2 environment of the web view, a process that starts or
// ends, and reads the page process of the web view again at each change: the renderer of the main frame ends with a crash or is
// replaced after a navigation to another site. WebView2 raises the event on the UI thread.
func (v *nativeWebview) watchProcesses() error {
	core, err := queryInterface(v.core, &iidWebview2, "ICoreWebView2_2")
	if err != nil {
		return err
	}
	var environment uintptr
	result := comCall(core, webview2GetEnvironment, uintptr(unsafe.Pointer(&environment)))
	comCall(core, slotRelease)
	if failedResult(result) {
		return resultError("get_Environment", result)
	}
	v.environment, err = queryInterface(environment, &iidEnvironment8, "ICoreWebView2Environment8")
	comCall(environment, slotRelease)
	if err != nil {
		return err
	}
	handler := newHandler(handlerVtables().valued, func(_, _ uintptr) { v.readPageProcess() })
	var token int64
	if result := comCall(v.environment, environment8AddProcessInfosChanged, handler, uintptr(unsafe.Pointer(&token))); failedResult(result) {
		comCall(handler, slotRelease)
		return resultError("add_ProcessInfosChanged", result)
	}
	v.processes, v.processesToken = handler, token
	return nil
}

// currentPageProcess is the page process of the web view: the renderer process that runs its main frame, 0 before one runs it.
func (v *nativeWebview) currentPageProcess() uint32 {
	webviewsMu.Lock()
	defer webviewsMu.Unlock()
	return v.pageProcess
}

// readPageProcess reads the page process of the web view again and records it when WebView2 answers. WebView2 names no renderer of a
// web view: GetProcessExtendedInfos of the environment lists the frames that each renderer runs, and the renderer that runs the main
// frame of the web view (ICoreWebView2_20::FrameId) is its page process. WebView2 answers on the UI thread in a later turn of the message
// loop, so the facts of the window give the answer of the last read that completed. A failure is stored as a native record, as
// the other failures of the events of the web view are.
func (v *nativeWebview) readPageProcess() {
	if err := v.requestPageProcess(); err != nil {
		logError("web view process", fmt.Sprintf("window %#x: %v", v.window, err))
	}
}

func (v *nativeWebview) requestPageProcess() error {
	// A web view without its environment, whose watch failed or which was released, has no process list to read.
	if v.environment == 0 {
		return errors.New("the web view has no environment")
	}
	core, err := queryInterface(v.core, &iidWebview20, "ICoreWebView2_20")
	if err != nil {
		return err
	}
	var frame uint32
	result := comCall(core, webview20GetFrameId, uintptr(unsafe.Pointer(&frame)))
	comCall(core, slotRelease)
	if uint32(result) == errorInvalidStateResult {
		// WebView2 answers ERROR_INVALID_STATE for the main frame of a web view that closed, whose renderers end, or that has no page
		// yet: no renderer runs its main frame, so it has no page process, and the answer of an earlier read is dropped.
		webviewsMu.Lock()
		v.pageReads++
		v.pageProcess = 0
		webviewsMu.Unlock()
		return nil
	}
	if failedResult(result) {
		return resultError("get_FrameId", result)
	}
	environment, err := queryInterface(v.environment, &iidEnvironment13, "ICoreWebView2Environment13")
	if err != nil {
		return err
	}
	defer comCall(environment, slotRelease)
	webviewsMu.Lock()
	v.pageReads++
	read := v.pageReads
	webviewsMu.Unlock()
	handler := newHandler(handlerVtables().valued, func(result, infos uintptr) {
		if failedResult(result) {
			logError("web view process", fmt.Sprintf("window %#x: %v", v.window, resultError("GetProcessExtendedInfos", result)))
			return
		}
		process, err := rendererOf(frame, infos)
		if err != nil {
			logError("web view process", fmt.Sprintf("window %#x: %v", v.window, err))
			return
		}
		webviewsMu.Lock()
		defer webviewsMu.Unlock()
		// The answer of a later read replaces this one.
		if v.pageReads == read {
			v.pageProcess = process
		}
	})
	defer comCall(handler, slotRelease)
	if result := comCall(environment, environment13GetProcessExtendedInfos, handler); failedResult(result) {
		return resultError("GetProcessExtendedInfos", result)
	}
	return nil
}

// rendererOf returns the renderer process among infos, an ICoreWebView2ProcessExtendedInfoCollection, that runs the frame whose
// identifier is frame, 0 when no renderer runs it.
func rendererOf(frame uint32, infos uintptr) (uint32, error) {
	var count uint32
	if result := comCall(infos, processInfosGetCount, uintptr(unsafe.Pointer(&count))); failedResult(result) {
		return 0, resultError("get_Count", result)
	}
	for index := uint32(0); index < count; index++ {
		process, found, err := rendererAt(frame, infos, index)
		if err != nil || found {
			return process, err
		}
	}
	return 0, nil
}

// rendererAt tells whether the process at index of infos is a renderer that runs the frame whose identifier is frame, with its id.
func rendererAt(frame uint32, infos uintptr, index uint32) (uint32, bool, error) {
	var info uintptr
	if result := comCall(infos, processInfosGetValueAtIndex, uintptr(index), uintptr(unsafe.Pointer(&info))); failedResult(result) {
		return 0, false, resultError("GetValueAtIndex", result)
	}
	defer comCall(info, slotRelease)
	var process uintptr
	if result := comCall(info, processExtendedInfoGetProcessInfo, uintptr(unsafe.Pointer(&process))); failedResult(result) {
		return 0, false, resultError("get_ProcessInfo", result)
	}
	defer comCall(process, slotRelease)
	var kind int32
	if result := comCall(process, processInfoGetKind, uintptr(unsafe.Pointer(&kind))); failedResult(result) {
		return 0, false, resultError("get_Kind", result)
	}
	if kind != processKindRenderer {
		return 0, false, nil
	}
	var frames uintptr
	if result := comCall(info, processExtendedInfoGetAssociatedFrames, uintptr(unsafe.Pointer(&frames))); failedResult(result) {
		return 0, false, resultError("get_AssociatedFrameInfos", result)
	}
	defer comCall(frames, slotRelease)
	var iterator uintptr
	if result := comCall(frames, frameInfosGetIterator, uintptr(unsafe.Pointer(&iterator))); failedResult(result) {
		return 0, false, resultError("GetIterator", result)
	}
	defer comCall(iterator, slotRelease)
	for {
		var current int32
		if result := comCall(iterator, frameIteratorHasCurrent, uintptr(unsafe.Pointer(&current))); failedResult(result) {
			return 0, false, resultError("get_HasCurrentFrameInfo", result)
		}
		if current == 0 {
			return 0, false, nil
		}
		id, err := currentFrameID(iterator)
		if err != nil {
			return 0, false, err
		}
		if id == frame {
			var pid int32
			if result := comCall(process, processInfoGetProcessId, uintptr(unsafe.Pointer(&pid))); failedResult(result) {
				return 0, false, resultError("get_ProcessId", result)
			}
			if pid <= 0 {
				return 0, false, fmt.Errorf("the renderer of the main frame has the process id %d", pid)
			}
			return uint32(pid), true, nil
		}
		var more int32
		if result := comCall(iterator, frameIteratorMoveNext, uintptr(unsafe.Pointer(&more))); failedResult(result) {
			return 0, false, resultError("MoveNext", result)
		}
	}
}

// currentFrameID returns the identifier of the frame at the place of iterator.
func currentFrameID(iterator uintptr) (uint32, error) {
	var each uintptr
	if result := comCall(iterator, frameIteratorGetCurrent, uintptr(unsafe.Pointer(&each))); failedResult(result) {
		return 0, resultError("GetCurrentFrameInfo", result)
	}
	defer comCall(each, slotRelease)
	info, err := queryInterface(each, &iidFrameInfo2, "ICoreWebView2FrameInfo2")
	if err != nil {
		return 0, err
	}
	defer comCall(info, slotRelease)
	var id uint32
	if result := comCall(info, frameInfo2GetFrameId, uintptr(unsafe.Pointer(&id))); failedResult(result) {
		return 0, resultError("get_FrameId", result)
	}
	return id, nil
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
		return errors.New("the main web view was not registered: the framework set no web view of the window")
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
// frame of the window through the desktop window manager, its window buttons, and prefers-color-scheme of its pages through the profile of the web view,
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
	if err := setButtonsDark(uintptr(window), dark); err != nil {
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
	return callDevToolsOn(v.core, call, complete)
}

// callDevToolsOn starts a call of the DevTools protocol in the ICoreWebView2 core. complete runs on the UI thread.
func callDevToolsOn(core uintptr, call devToolsCall, complete func(error)) error {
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
	if result := comCall(core, webviewCallDevToolsProtocolMethod, uintptr(unsafe.Pointer(method)), uintptr(unsafe.Pointer(params)), handler); failedResult(result) {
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

// AlignRect fits a region of the page of window inward to the device pixels of the window: a device pixel is 1 / scale of a coordinate
// of the page at the scale of the DPI of the window (GetDpiForWindow / 96), so each edge moves inward to the nearest device pixel, as
// Linux fits it at the scale factor of GTK. It answers that scale. Call it on the UI thread.
func (implementation) AlignRect(window platform.Window, at platform.Rect) (platform.Rect, float64, error) {
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error.
	dpi, _, _ := procGetDpiForWindow.Call(uintptr(window))
	if dpi == 0 {
		return platform.Rect{}, 0, errors.New("pixel alignment: the handle names no window")
	}
	scale := float64(dpi) / 96
	left, top := math.Ceil(at.X*scale)/scale, math.Ceil(at.Y*scale)/scale
	right, bottom := math.Floor((at.X+at.W)*scale)/scale, math.Floor((at.Y+at.H)*scale)/scale
	return platform.Rect{X: left, Y: top, W: math.Max(right-left, 0), H: math.Max(bottom-top, 0)}, scale, nil
}

// The native web views that the host adds to a window (docs/spec/native-surfaces.md#native-web-views-on-windows). A native web view is a
// WebView2 with windowed hosting in a container child window of the class addedWebviewClass in the top-level window of its window,
// created in the environment of the main web view of that window. WebView2 gives the controller in a later turn of the message loop, so
// the view keeps the operations that come before it and applies them in their order when it comes. Call every function on the UI
// thread, which owns the windows and the WebView2.

// addedWebviewClass is the class of the container windows of the native web views.
const addedWebviewClass = "soksak-native-webview"

// The vtable slots that only the native web views call (WebView2.h); com.go declares those that the regions call too.
const (
	webviewAddContentLoading             = 9
	webviewRemoveContentLoading          = 10
	webviewAddScriptOnDocumentCreated    = 27
	webviewExecuteScript                 = 29
	webview2AddDOMContentLoaded          = 64
	webview2RemoveDOMContentLoaded       = 65
	webMessageArgsGetSource              = 3
	webMessageArgsTryGetWebMessageAsText = 5
	backgroundOnScript                   = "window.__soksakBackground = true"
	backgroundOffScript                  = "window.__soksakBackground = false"
	addedWebviewLog                      = "native webview"
)

// addedWebview is one native web view that the host added.
type addedWebview struct {
	// container is the child window that holds the controller, and top the top-level window of its window.
	container, top uintptr
	identifier     uint64
	// name is the identifier of the native view that the hit test of the window answers.
	name string
	// base is the address of the main page at the creation, against which a navigation resolves and whose origin a message needs.
	base                            *url.URL
	script                          string
	transparent, hidden, background bool
	// radius is the corner radius of a modal in device-independent pixels, 0 for square corners.
	radius             float64
	receive, committed func(uint64, string)
	terminated         func(uint64)
	// controller and core are the WebView2 of the view, and core2 its ICoreWebView2_2, 0 until WebView2 gave the controller. refused
	// tells that WebView2 refused it, so the view stays empty.
	controller, core, core2 uintptr
	refused                 bool
	// pending holds the operations that came before the controller, in their order.
	pending []func()
	// closed tells that the view was closed, also before its controller came.
	closed bool
	// The handlers of the events of the view and their subscriptions.
	messages, loading, loaded, failed                     uintptr
	messagesToken, loadingToken, loadedToken, failedToken int64
	// queue sends the injected input of the view through its DevTools protocol, and marked is the marked text that the last step of
	// input.text left in its page.
	queue  inputQueue
	marked string
}

// controllers counts the creations of the controllers of native web views that WebView2 has not answered and the controllers that
// the native web views hold.
var controllers struct {
	sync.Mutex
	creating, open int
	// created are the functions that wait for the end of the creations.
	created []func()
}

// countControllers changes the counts of controllers by creating and open.
func countControllers(creating, open int) {
	controllers.Lock()
	controllers.creating += creating
	controllers.open += open
	var created []func()
	if controllers.creating == 0 {
		created, controllers.created = controllers.created, nil
	}
	controllers.Unlock()
	for _, done := range created {
		done()
	}
}

// AfterNativeWebviewsCreated calls done when WebView2 answered every creation of a controller of a native web view, at once when none
// waits. The native test interface of the Go host tests waits for it before it counts the controllers. Call it on the UI thread, where
// done runs.
func AfterNativeWebviewsCreated(done func()) {
	controllers.Lock()
	if controllers.creating != 0 {
		controllers.created = append(controllers.created, done)
		controllers.Unlock()
		return
	}
	controllers.Unlock()
	done()
}

// NativeWebviewControllers returns the creations of the controllers of native web views that WebView2 has not answered and the
// controllers that the native web views hold. The native test interface of the Go host tests reads them before it waits for the end of
// the browser process, which an open controller keeps running. Call it on any thread.
func NativeWebviewControllers() (creating, open int) {
	controllers.Lock()
	defer controllers.Unlock()
	return controllers.creating, controllers.open
}

// addedWebviews holds each native web view that exists, by its container window.
var addedWebviews = struct {
	sync.Mutex
	of map[uintptr]*addedWebview
}{of: map[uintptr]*addedWebview{}}

// registerAddedWebviewClass registers the class of the containers once.
var registerAddedWebviewClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(addedWebviewClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(addedWebviewProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", addedWebviewClass, err)
	}
	return nil
})

// addedWebviewProc is the window procedure of a container: the controller fills the container after each change of its size, and the
// destruction of the container ends its view, also when its window is destroyed.
func addedWebviewProc(window, message, wParam, lParam uintptr) uintptr {
	switch message {
	case wmSize:
		if view := addedWebviewAt(window); view != nil {
			view.fill()
			view.round()
		}
	case wmDestroy:
		if view := addedWebviewAt(window); view != nil {
			view.end()
		}
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// addedWebviewAt returns the native web view of the container window, nil for another window.
func addedWebviewAt(window uintptr) *addedWebview {
	addedWebviews.Lock()
	defer addedWebviews.Unlock()
	return addedWebviews.of[window]
}

// addedWebviewOf returns the open native web view of the handle, or an error that names what for a handle that names none.
func addedWebviewOf(view unsafe.Pointer, what string) (*addedWebview, error) {
	if found := addedWebviewAt(pointerWindow(view)); found != nil && !found.closed {
		return found, nil
	}
	return nil, fmt.Errorf("%s names no native web view: %#x", what, pointerWindow(view))
}

// lowestAddedWebview returns the lowest container of a native web view among the child windows of parent, 0 when it has none.
func lowestAddedWebview(parent uintptr) uintptr {
	addedWebviews.Lock()
	defer addedWebviews.Unlock()
	lowest := uintptr(0)
	for child := relatedWindow(parent, gwChild); child != 0; child = relatedWindow(child, gwHwndNext) {
		if addedWebviews.of[child] != nil {
			lowest = child
		}
	}
	return lowest
}

// deliveries runs the callbacks of the host for the native web views outside the UI thread, one after another in their order, because
// a callback may wait for a step of the UI thread.
var deliveries struct {
	sync.Mutex
	tasks   []func()
	running bool
}

// deliver runs task after the tasks that were given before it, on a goroutine that runs while tasks wait.
func deliver(task func()) {
	deliveries.Lock()
	deliveries.tasks = append(deliveries.tasks, task)
	if deliveries.running {
		deliveries.Unlock()
		return
	}
	deliveries.running = true
	deliveries.Unlock()
	go func() {
		for {
			deliveries.Lock()
			if len(deliveries.tasks) == 0 {
				deliveries.running = false
				deliveries.Unlock()
				return
			}
			next := deliveries.tasks[0]
			deliveries.tasks = deliveries.tasks[1:]
			deliveries.Unlock()
			next()
		}
	}()
}

// webviewSource returns the address of the document of a WebView2, empty for a document without one.
func webviewSource(core uintptr) (string, error) {
	var text uintptr
	if result := comCall(core, webviewGetSource, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		return "", resultError("get_Source", result)
	}
	source := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	return source, nil
}

// webviewEnvironment returns the ICoreWebView2Environment of a WebView2 with one reference, which the caller releases.
func webviewEnvironment(core uintptr) (uintptr, error) {
	core2, err := queryInterface(core, &iidWebview2, "ICoreWebView2_2")
	if err != nil {
		return 0, err
	}
	defer comCall(core2, slotRelease)
	var environment uintptr
	if result := comCall(core2, webview2GetEnvironment, uintptr(unsafe.Pointer(&environment))); failedResult(result) {
		return 0, resultError("get_Environment", result)
	}
	return environment, nil
}

// putBounds sets the bounds of a controller in the pixels of its parent window. A RECT goes by value as the calling convention of the
// architecture passes it: by the address of a copy on amd64, and in two registers on arm64, whose composites of at most 16 bytes go in
// registers.
func putBounds(controller uintptr, bounds rect) error {
	var result uintptr
	switch runtime.GOARCH {
	case "amd64":
		copied := bounds
		result = comCall(controller, controllerPutBounds, uintptr(unsafe.Pointer(&copied)))
	case "arm64":
		words := (*[2]uintptr)(unsafe.Pointer(&bounds))
		result = comCall(controller, controllerPutBounds, words[0], words[1])
	default:
		return fmt.Errorf("a RECT by value is not known on %s", runtime.GOARCH)
	}
	if failedResult(result) {
		return resultError("put_Bounds", result)
	}
	return nil
}

// CreateWebview adds a native web view to window: a container child window above the surface hosts of the window and below its window
// buttons, at the frame of the options and shown unless they hide it, in which WebView2 creates the controller in a later turn. A window
// without a registered main web view has none.
func (implementation) CreateWebview(window platform.Window, options platform.WebviewOptions) (unsafe.Pointer, error) {
	main, err := mainWebviewOf(window)
	if err != nil {
		return nil, fmt.Errorf("native webview: %w", err)
	}
	if !isRectangle(options.X, options.Y, options.Width, options.Height) {
		return nil, errors.New("native webview: the frame is no rectangle")
	}
	if _, err := sys.UTF16PtrFromString(options.Script); err != nil {
		return nil, fmt.Errorf("native webview: the script: %w", err)
	}
	source, err := webviewSource(main.core)
	if err != nil {
		return nil, fmt.Errorf("native webview: the address of the main page: %w", err)
	}
	base, err := url.Parse(source)
	if err != nil || base.Scheme == "" {
		return nil, fmt.Errorf("native webview: the address of the main page is no URL: %q", source)
	}
	if err := registerAddedWebviewClass(); err != nil {
		return nil, fmt.Errorf("native webview: %w", err)
	}
	environment, err := webviewEnvironment(main.core)
	if err != nil {
		return nil, fmt.Errorf("native webview: %w", err)
	}
	defer comCall(environment, slotRelease)
	class, err := sys.UTF16PtrFromString(addedWebviewClass)
	if err != nil {
		return nil, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return nil, fmt.Errorf("native webview module: %w", err)
	}
	top := uintptr(window)
	container, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), 0, wsChild|wsClipChildren|wsClipSiblings, 0, 0, 0, 0,
		top, 0, instance, 0)
	if container == 0 {
		return nil, fmt.Errorf("native webview creation: %w", err)
	}
	view := &addedWebview{container: container, top: top, identifier: options.Identifier, name: options.Name, base: base,
		script: options.Script, transparent: options.Transparent, hidden: options.Hidden, receive: options.Receive,
		committed: options.Committed, terminated: options.Terminated}
	view.queue = inputQueue{send: view.callDevTools, after: afterOnUIThread}
	addedWebviews.Lock()
	addedWebviews.of[container] = view
	addedWebviews.Unlock()
	fail := func(err error) (unsafe.Pointer, error) {
		view.closed = true
		// default: the container that this function created is destroyed, and its window procedure forgets the view.
		procDestroyWindow.Call(container)
		return nil, fmt.Errorf("native webview: %w", err)
	}
	if placed, _, err := procSetWindowPos.Call(container, topPlace(top), 0, 0, 0, 0, swpNoMove|swpNoSize|swpNoActivate); placed == 0 {
		return fail(fmt.Errorf("the order: %w", err))
	}
	if err := view.place(options.X, options.Y, options.Width, options.Height); err != nil {
		return fail(err)
	}
	if !options.Hidden {
		// default: ShowWindow answers the earlier visibility, which is no failure.
		procShowWindow.Call(container, swShowNA)
	}
	handler := newHandler(handlerVtables().valued, view.controllerCame)
	result := comCall(environment, environmentCreateController, container, handler)
	comCall(handler, slotRelease)
	if failedResult(result) {
		return fail(resultError("CreateCoreWebView2Controller", result))
	}
	countControllers(1, 0)
	return windowPointer(container), nil
}

// place places the container at the frame x, y, width, height in device-independent pixels of the page of the main web view, with each
// edge rounded to the nearest pixel, as a surface host is placed.
func (v *addedWebview) place(x, y, width, height float64) error {
	if !isRectangle(x, y, width, height) {
		return errors.New("the frame of a native web view is no rectangle")
	}
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error that GetLastError reads.
	dpi, _, _ := procGetDpiForWindow.Call(v.top)
	if dpi == 0 {
		return fmt.Errorf("the window %#x has no DPI", v.top)
	}
	origin, err := mainPageOrigin(v.top, v.top)
	if err != nil {
		return err
	}
	edges := pixelEdges(x, y, width, height, float64(dpi)/96)
	if placed, _, err := procSetWindowPos.Call(v.container, 0, uintptr(edges.left+origin[0]), uintptr(edges.top+origin[1]),
		uintptr(edges.right-edges.left), uintptr(edges.bottom-edges.top), swpNoZOrder|swpNoActivate); placed == 0 {
		return fmt.Errorf("the frame of %#x: %w", v.container, err)
	}
	return nil
}

// fill makes the controller fill the client area of the container.
func (v *addedWebview) fill() {
	if v.controller == 0 {
		return
	}
	var client rect
	if got, _, err := procGetClientRect.Call(v.container, uintptr(unsafe.Pointer(&client))); got == 0 {
		logError(addedWebviewLog, fmt.Sprintf("the client area of %#x: %v", v.container, err))
		return
	}
	if err := putBounds(v.controller, client); err != nil {
		logError(addedWebviewLog, fmt.Sprintf("the bounds of the native web view %d: %v", v.identifier, err))
	}
}

// whenReady runs op at once when the controller exists, and keeps it until the controller comes otherwise. A view whose controller
// WebView2 refused runs nothing, and the refusal names the operation.
func (v *addedWebview) whenReady(what string, op func()) {
	switch {
	case v.controller != 0:
		op()
	case v.refused:
		logError(addedWebviewLog, fmt.Sprintf("%s: the native web view %d has no controller", what, v.identifier))
	default:
		v.pending = append(v.pending, op)
	}
}

// controllerCame receives the controller of the view from WebView2 on the UI thread: a view that closed meanwhile closes it, and an open
// view starts it and applies the operations that waited.
func (v *addedWebview) controllerCame(result, controller uintptr) {
	countControllers(-1, 0)
	// silent: WebView2 aborts the creation in a container that the close destroyed, and a closed view takes no controller.
	if v.closed && (failedResult(result) || controller == 0) {
		return
	}
	if failedResult(result) || controller == 0 {
		v.refused = true
		v.pending = nil
		logError(addedWebviewLog, fmt.Sprintf("the native web view %d: %v", v.identifier, resultError("CreateCoreWebView2Controller", result)))
		return
	}
	// The view holds the controller until its end.
	comCall(controller, slotAddRef)
	if v.closed {
		comCall(controller, controllerClose)
		comCall(controller, slotRelease)
		return
	}
	v.controller = controller
	countControllers(0, 1)
	if err := v.start(); err != nil {
		logError(addedWebviewLog, fmt.Sprintf("the native web view %d: %v", v.identifier, err))
		v.release()
		v.refused = true
		v.pending = nil
		return
	}
	pending := v.pending
	v.pending = nil
	for _, op := range pending {
		op()
	}
}

// start fills the container with the controller, sets its visibility and its background, subscribes to the events of the view and adds
// the script of the host, before any navigation of the view.
func (v *addedWebview) start() error {
	if result := comCall(v.controller, controllerGetCoreWebView2, uintptr(unsafe.Pointer(&v.core))); failedResult(result) || v.core == 0 {
		return resultError("get_CoreWebView2", result)
	}
	core2, err := queryInterface(v.core, &iidWebview2, "ICoreWebView2_2")
	if err != nil {
		return err
	}
	v.core2 = core2
	v.fill()
	if err := v.setVisible(); err != nil {
		return err
	}
	if v.transparent {
		controller, err := queryInterface(v.controller, &iidController2, "ICoreWebView2Controller2")
		if err != nil {
			return err
		}
		// COREWEBVIEW2_COLOR is four bytes A, R, G and B passed by value; all zero is transparent.
		result := comCall(controller, controller2PutDefaultBackgroundColor, 0)
		comCall(controller, slotRelease)
		if failedResult(result) {
			return resultError("put_DefaultBackgroundColor", result)
		}
	}
	if err := v.subscribe(); err != nil {
		return err
	}
	// silent: an empty script of the host runs nothing, and WebView2 refuses to add it.
	if v.script == "" {
		return nil
	}
	script, err := sys.UTF16PtrFromString(v.script)
	if err != nil {
		return err
	}
	identifier := v.identifier
	added := newHandler(handlerVtables().valued, func(result, _ uintptr) {
		if failedResult(result) {
			logError(addedWebviewLog, fmt.Sprintf("the script of the host in the native web view %d: %v", identifier,
				resultError("AddScriptToExecuteOnDocumentCreated", result)))
		}
	})
	defer comCall(added, slotRelease)
	if result := comCall(v.core, webviewAddScriptOnDocumentCreated, uintptr(unsafe.Pointer(script)), added); failedResult(result) {
		return resultError("AddScriptToExecuteOnDocumentCreated", result)
	}
	return nil
}

// setVisible makes the controller visible while the view is shown, so a hidden view runs no animation frame.
func (v *addedWebview) setVisible() error {
	visible := uintptr(1)
	if v.hidden {
		visible = 0
	}
	if result := comCall(v.controller, controllerPutIsVisible, visible); failedResult(result) {
		return resultError("put_IsVisible", result)
	}
	return nil
}

// subscribe subscribes to the messages, the commits, the loads and the process failures of the view, which WebView2 raises on the UI
// thread.
func (v *addedWebview) subscribe() error {
	v.messages = newHandler(handlerVtables().valued, func(_, args uintptr) { v.messaged(args) })
	if result := comCall(v.core, webviewAddWebMessageReceived, v.messages, uintptr(unsafe.Pointer(&v.messagesToken))); failedResult(result) {
		return resultError("add_WebMessageReceived", result)
	}
	v.loading = newHandler(handlerVtables().valued, func(_, _ uintptr) { v.contentLoading() })
	if result := comCall(v.core, webviewAddContentLoading, v.loading, uintptr(unsafe.Pointer(&v.loadingToken))); failedResult(result) {
		return resultError("add_ContentLoading", result)
	}
	v.loaded = newHandler(handlerVtables().valued, func(_, _ uintptr) { v.applyBackground() })
	if result := comCall(v.core2, webview2AddDOMContentLoaded, v.loaded, uintptr(unsafe.Pointer(&v.loadedToken))); failedResult(result) {
		return resultError("add_DOMContentLoaded", result)
	}
	v.failed = newHandler(handlerVtables().valued, func(_, args uintptr) { v.processFailed(args) })
	if result := comCall(v.core, webviewAddProcessFailed, v.failed, uintptr(unsafe.Pointer(&v.failedToken))); failedResult(result) {
		return resultError("add_ProcessFailed", result)
	}
	return nil
}

// messaged delivers a string message of a document of the origin of the main page to the host, and records the refusal of any other.
func (v *addedWebview) messaged(args uintptr) {
	var text uintptr
	if result := comCall(args, webMessageArgsGetSource, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		logError(addedWebviewLog, fmt.Sprintf("the source of a message of the native web view %d: %v", v.identifier, resultError("get_Source", result)))
		return
	}
	source := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	if from, err := url.Parse(source); err != nil || from.Scheme != v.base.Scheme || from.Host != v.base.Host {
		logError(addedWebviewLog, "a message of a document outside the origin of the main page is refused")
		return
	}
	if result := comCall(args, webMessageArgsTryGetWebMessageAsText, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		logError(addedWebviewLog, "a message that is not a string is refused")
		return
	}
	body := sys.UTF16ToString(wideAt(text))
	// default: CoTaskMemFree returns nothing and sets no error.
	procCoTaskMemFree.Call(text)
	// silent: a view without a receiver belongs to a caller that takes no message.
	if receive := v.receive; receive != nil {
		identifier := v.identifier
		deliver(func() { receive(identifier, body) })
	}
}

// contentLoading gives the host the address of the document that the view started to show.
func (v *addedWebview) contentLoading() {
	address, err := webviewSource(v.core)
	if err != nil {
		logError(addedWebviewLog, fmt.Sprintf("the commit of the native web view %d: %v", v.identifier, err))
		return
	}
	// silent: a view without a receiver of its commits belongs to a caller that takes none.
	if committed := v.committed; committed != nil {
		identifier := v.identifier
		deliver(func() { committed(identifier, address) })
	}
}

// applyBackground gives the background flag of the view to its document.
func (v *addedWebview) applyBackground() {
	script := backgroundOffScript
	if v.background {
		script = backgroundOnScript
	}
	v.execute(script, "the background flag")
}

// processFailed records a process failure of the view whose kind ends its page and gives the host the end of the view.
func (v *addedWebview) processFailed(args uintptr) {
	var kind int32
	if result := comCall(args, processFailedArgsGetKind, uintptr(unsafe.Pointer(&kind))); failedResult(result) {
		logError(addedWebviewLog, fmt.Sprintf("the native web view %d: %v", v.identifier, resultError("ProcessFailedKind", result)))
		return
	}
	if processFailureOf(kind) != pageEnded {
		logInfo(addedWebviewLog, fmt.Sprintf("the native web view %d: process failure %d", v.identifier, kind))
		return
	}
	logError(addedWebviewLog, fmt.Sprintf("the page process of the native web view %d ended: process failure %d", v.identifier, kind))
	// silent: a view without a receiver of its end belongs to a caller that takes none.
	if terminated := v.terminated; terminated != nil {
		identifier := v.identifier
		deliver(func() { terminated(identifier) })
	}
}

// execute runs script in the document of the view and records its failure with its role.
func (v *addedWebview) execute(script, role string) {
	text, err := sys.UTF16PtrFromString(script)
	if err != nil {
		logError(addedWebviewLog, fmt.Sprintf("%s: %v", role, err))
		return
	}
	identifier := v.identifier
	done := newHandler(handlerVtables().valued, func(result, _ uintptr) {
		if failedResult(result) {
			logError(addedWebviewLog, fmt.Sprintf("%s in the native web view %d failed: %v", role, identifier, resultError("ExecuteScript", result)))
		}
	})
	defer comCall(done, slotRelease)
	if result := comCall(v.core, webviewExecuteScript, uintptr(unsafe.Pointer(text)), done); failedResult(result) {
		logError(addedWebviewLog, fmt.Sprintf("%s in the native web view %d failed: %v", role, identifier, resultError("ExecuteScript", result)))
	}
}

// release ends the subscriptions of the view and closes and releases its controller.
func (v *addedWebview) release() {
	if v.core != 0 {
		for _, subscription := range []struct {
			on      uintptr
			slot    int
			handler uintptr
			token   int64
		}{
			{v.core, webviewRemoveWebMessageReceived, v.messages, v.messagesToken},
			{v.core, webviewRemoveContentLoading, v.loading, v.loadingToken},
			{v.core2, webview2RemoveDOMContentLoaded, v.loaded, v.loadedToken},
			{v.core, webviewRemoveProcessFailed, v.failed, v.failedToken},
		} {
			if subscription.handler == 0 || subscription.on == 0 {
				continue
			}
			comCall(subscription.on, subscription.slot, uintptr(subscription.token))
			comCall(subscription.handler, slotRelease)
		}
		v.messages, v.loading, v.loaded, v.failed = 0, 0, 0, 0
	}
	if v.core2 != 0 {
		comCall(v.core2, slotRelease)
		v.core2 = 0
	}
	if v.core != 0 {
		comCall(v.core, slotRelease)
		v.core = 0
	}
	if v.controller != 0 {
		if result := comCall(v.controller, controllerClose); failedResult(result) {
			logError(addedWebviewLog, fmt.Sprintf("the native web view %d: %v", v.identifier, resultError("Close", result)))
		}
		comCall(v.controller, slotRelease)
		v.controller = 0
		countControllers(0, -1)
	}
}

// end forgets the view at the destruction of its container and releases its controller; a controller that comes later is closed. The
// open presses of its window in the view end, and the view leaves the virtual key window.
func (v *addedWebview) end() {
	addedWebviews.Lock()
	delete(addedWebviews.of, v.container)
	addedWebviews.Unlock()
	v.closed = true
	v.pending = nil
	forgetVirtualKey(&v.queue)
	if main, err := webviewOf(v.top); err == nil && main.presses.holder != "" && main.pressView == v.container {
		logInfo("input inject", fmt.Sprintf("the close of the native web view %d ended the presses of pointer %s in it", v.identifier,
			main.presses.holder))
		main.presses.open, main.presses.holder, main.pressView = [2]bool{}, "", 0
	}
	v.release()
}

// callDevTools starts a call of the DevTools protocol of the view, which needs its controller.
func (v *addedWebview) callDevTools(call devToolsCall, complete func(error)) error {
	if v.core == 0 {
		return fmt.Errorf("the native web view %d has no controller", v.identifier)
	}
	return callDevToolsOn(v.core, call, complete)
}

// focusedAddedWebview returns the open native web view of window other than the container except whose container holds the focus of
// the thread, nil when the focus is in none.
func focusedAddedWebview(window, except uintptr) *addedWebview {
	// default: GetFocus answers 0 when the thread holds no focus and sets no error.
	focus, _, _ := procGetFocus.Call()
	if focus == 0 {
		return nil
	}
	addedWebviews.Lock()
	defer addedWebviews.Unlock()
	for container, view := range addedWebviews.of {
		if view.top != window || container == except || view.closed {
			continue
		}
		// default: IsChild answers whether the focus window is inside the container and sets no error.
		if inside, _, _ := procIsChild.Call(container, focus); focus == container || inside != 0 {
			return view
		}
	}
	return nil
}

// NavigateWebview opens address relative to the address of the main page at the creation of view. An address that does not resolve
// starts no load and answers false, and so does a navigation that WebView2 refuses.
func (implementation) NavigateWebview(view unsafe.Pointer, address string) bool {
	added, err := addedWebviewOf(view, "the navigation")
	if err != nil {
		logError(addedWebviewLog, err.Error())
		return false
	}
	target, err := added.base.Parse(address)
	if err != nil {
		return false
	}
	text, err := sys.UTF16PtrFromString(target.String())
	if err != nil {
		return false
	}
	navigate := func() uintptr { return comCall(added.core, webviewNavigate, uintptr(unsafe.Pointer(text))) }
	if added.controller != 0 {
		if result := navigate(); failedResult(result) {
			logError(addedWebviewLog, fmt.Sprintf("the navigation of the native web view %d to %s: %v", added.identifier, target, resultError("Navigate", result)))
			return false
		}
		return true
	}
	added.whenReady("the navigation", func() {
		if result := navigate(); failedResult(result) {
			logError(addedWebviewLog, fmt.Sprintf("the navigation of the native web view %d to %s: %v", added.identifier, target, resultError("Navigate", result)))
		}
	})
	return !added.refused
}

// SetWebviewBounds places view at the frame in device-independent pixels of the page of the main web view.
func (implementation) SetWebviewBounds(view unsafe.Pointer, x, y, width, height float64) {
	added, err := addedWebviewOf(view, "the frame")
	if err == nil {
		err = added.place(x, y, width, height)
	}
	if err != nil {
		logError(addedWebviewLog, err.Error())
	}
}

// SetWebviewHidden hides or shows view: its container and the visibility of its controller.
func (implementation) SetWebviewHidden(view unsafe.Pointer, hidden bool) {
	added, err := addedWebviewOf(view, "the visibility")
	if err != nil {
		logError(addedWebviewLog, err.Error())
		return
	}
	added.hidden = hidden
	command := uintptr(swShowNA)
	if hidden {
		command = swHide
	}
	// default: ShowWindow answers the earlier visibility, which is no failure.
	procShowWindow.Call(added.container, command)
	if added.controller != 0 {
		if err := added.setVisible(); err != nil {
			logError(addedWebviewLog, fmt.Sprintf("the native web view %d: %v", added.identifier, err))
		}
	}
}

// SetWebviewBackground sets window.__soksakBackground of the document of view, and of each later document at its DOMContentLoaded.
func (implementation) SetWebviewBackground(view unsafe.Pointer, enabled bool) {
	added, err := addedWebviewOf(view, "the background")
	if err != nil {
		logError(addedWebviewLog, err.Error())
		return
	}
	added.background = enabled
	added.whenReady("the background", added.applyBackground)
}

// EvaluateScript runs script in the document of view, after the scripts that came before it.
func (implementation) EvaluateScript(view unsafe.Pointer, script string) {
	added, err := addedWebviewOf(view, "the script")
	if err != nil {
		logError(addedWebviewLog, err.Error())
		return
	}
	added.whenReady("a script of the host", func() { added.execute(script, "a script of the host") })
}

// CloseWebview closes the controller of view and destroys its container, whose destruction ends the view.
func (implementation) CloseWebview(view unsafe.Pointer) {
	added, err := addedWebviewOf(view, "the close")
	if err != nil {
		logError(addedWebviewLog, err.Error())
		return
	}
	added.closed = true
	// The controller closes while its parent window exists, before the destruction of the container.
	added.release()
	// default: the destruction of an existing container does not fail, and its window procedure ends the view.
	procDestroyWindow.Call(added.container)
}

var (
	procCreateRoundRectRgn = gdi32.NewProc("CreateRoundRectRgn")
	procIsChild            = user32.NewProc("IsChild")
)

// ConfigureModal names the pane of view with title through the window text of its container and rounds its corners with radius in
// device-independent pixels.
func (implementation) ConfigureModal(view unsafe.Pointer, title string, radius float64) {
	added, err := addedWebviewOf(view, "the modal configuration")
	if err != nil {
		logError("modal", err.Error())
		return
	}
	if math.IsNaN(radius) || math.IsInf(radius, 0) || radius < 0 {
		logError("modal", fmt.Sprintf("the corner radius %v of a modal is no length", radius))
		return
	}
	text, err := sys.UTF16PtrFromString(title)
	if err != nil {
		logError("modal", fmt.Sprintf("the title of the modal: %v", err))
		return
	}
	if done, _, err := procSetWindowTextW.Call(added.container, uintptr(unsafe.Pointer(text))); done == 0 {
		logError("modal", fmt.Sprintf("the title of the modal: %v", err))
	}
	added.radius = radius
	added.round()
}

// round sets the window region of the container to a rounded rectangle of the radius at the DPI of the window, or removes the region
// for the radius 0.
func (v *addedWebview) round() {
	if v.radius == 0 {
		// default: SetWindowRgn with no region answers whether the region was removed, and the drawing follows either way.
		procSetWindowRgn.Call(v.container, 0, 1)
		return
	}
	var client rect
	if got, _, err := procGetClientRect.Call(v.container, uintptr(unsafe.Pointer(&client))); got == 0 {
		logError("modal", fmt.Sprintf("the client area of %#x: %v", v.container, err))
		return
	}
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error that GetLastError reads.
	dpi, _, _ := procGetDpiForWindow.Call(v.top)
	if dpi == 0 {
		logError("modal", fmt.Sprintf("the window %#x has no DPI", v.top))
		return
	}
	// CreateRoundRectRgn takes the width and the height of the ellipse of the corners and leaves out the right and the bottom edge.
	diameter := uintptr(math.Round(2 * v.radius * float64(dpi) / 96))
	region, _, err := procCreateRoundRectRgn.Call(0, 0, uintptr(client.right+1), uintptr(client.bottom+1), diameter, diameter)
	if region == 0 {
		logError("modal", fmt.Sprintf("the region of the corners: %v", err))
		return
	}
	// The system owns the region after SetWindowRgn took it.
	if done, _, err := procSetWindowRgn.Call(v.container, region, 1); done == 0 {
		// default: DeleteObject of a region that the system did not take frees it.
		procDeleteObject.Call(region)
		logError("modal", fmt.Sprintf("the region of the corners: %v", err))
	}
}

// FocusModal raises view directly below the window buttons and moves the keyboard into it, or gives the keyboard back to the workbench
// of its window unless a modal keeps it (docs/spec/native-surfaces.md#native-web-views-on-windows).
func (implementation) FocusModal(view unsafe.Pointer, take bool) {
	added, err := addedWebviewOf(view, "the keyboard move")
	if err != nil {
		logError("modal", err.Error())
		return
	}
	if !take {
		if !modalKeepsKeyboard(added.top, added.container) {
			focusWorkbenchNow(added.top)
		}
		return
	}
	if placed, _, err := procSetWindowPos.Call(added.container, topPlace(added.top), 0, 0, 0, 0, swpNoMove|swpNoSize|swpNoActivate); placed == 0 {
		logError("modal", fmt.Sprintf("the order of the modal: %v", err))
	}
	added.whenReady("the keyboard move", func() {
		if result := comCall(added.controller, controllerMoveFocus, 0); failedResult(result) { // COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC
			logError("modal", fmt.Sprintf("the native web view %d: %v", added.identifier, resultError("MoveFocus", result)))
		}
	})
}

// modalKeepsKeyboard tells whether a modal keeps the keyboard of window: its keys wait for a modal, or the focus is in a native web
// view of the window other than closing, a container that closes and keeps the keyboard no longer.
func modalKeepsKeyboard(window, closing uintptr) bool {
	keyboards.Lock()
	keyboard := keyboards.of[window]
	waiting := keyboard != nil && keyboard.modal
	keyboards.Unlock()
	if waiting {
		return true
	}
	return focusedAddedWebview(window, closing) != nil
}

// The fault point SOKSAK_FAULT_VIEW_PRESENTATION=hold of the presentation waits of the native web views, as on Linux
// (view_presentation_fault.h of the native library): the answer of a wait goes only after the presentation of the view and a release
// that came after the wait began, so a first paint that the system does not delay on demand arrives when the check releases it.
var heldPresentations struct {
	sync.Mutex
	releases uint64
	held     []func()
}

// presentationHeld tells whether the fault point holds the presentation waits, and records a value that names no fault.
func presentationHeld() bool {
	fault := os.Getenv("SOKSAK_FAULT_VIEW_PRESENTATION")
	if fault == "" {
		return false
	}
	if fault != "hold" {
		logError("view presentation fault", "SOKSAK_FAULT_VIEW_PRESENTATION names no fault")
		return false
	}
	return true
}

// ReleaseHeldPresentations delivers each answer that the fault point holds, and a wait that began before the call and presents after it
// goes at once. The native test interface of the Go host tests calls it, as the tests of Linux call the release of the native library.
// Call it on any thread.
func ReleaseHeldPresentations() {
	heldPresentations.Lock()
	heldPresentations.releases++
	held := heldPresentations.held
	heldPresentations.held = nil
	heldPresentations.Unlock()
	for _, answer := range held {
		deliver(answer)
	}
}

// AfterViewPresentation calls presented outside the UI thread after the presentation update of view (framesCall), which a view without
// its controller asks when the controller comes; a failed wait is recorded and still answers. It answers false for a handle that names
// no open native web view. Call it on any thread.
func (implementation) AfterViewPresentation(view unsafe.Pointer, presented func()) bool {
	if onUIThread() {
		return afterViewPresentation(view, presented)
	}
	var started bool
	asked := make(chan struct{})
	if err := post(func() { defer close(asked); started = afterViewPresentation(view, presented) }); err != nil {
		logError(addedWebviewLog, fmt.Sprintf("the presentation wait: %v", err))
		return false
	}
	// The message loop of the UI thread runs the task; the host runs that loop for its whole life.
	<-asked
	return started
}

func afterViewPresentation(view unsafe.Pointer, presented func()) bool {
	added, err := addedWebviewOf(view, "the presentation wait")
	if err != nil || added.refused {
		return false
	}
	held := presentationHeld()
	heldPresentations.Lock()
	releasesAtStart := heldPresentations.releases
	heldPresentations.Unlock()
	answer := func(err error) {
		if err != nil {
			logError("surface presentation", fmt.Sprintf("the native web view %d: %v", added.identifier, err))
		}
		heldPresentations.Lock()
		if held && heldPresentations.releases == releasesAtStart {
			heldPresentations.held = append(heldPresentations.held, presented)
			heldPresentations.Unlock()
			return
		}
		heldPresentations.Unlock()
		deliver(presented)
	}
	added.whenReady("the presentation wait", func() {
		if err := callDevToolsOn(added.core, framesCall, answer); err != nil {
			answer(err)
		}
	})
	return true
}

// shownAddedWebviews returns the native web views of window that are shown and have their controller.
func shownAddedWebviews(window uintptr) []*addedWebview {
	addedWebviews.Lock()
	defer addedWebviews.Unlock()
	var shown []*addedWebview
	for _, view := range addedWebviews.of {
		if view.top == window && view.controller != 0 && !view.closed && !view.hidden {
			shown = append(shown, view)
		}
	}
	return shown
}

// showing tells whether the view is still open and shown.
func (v *addedWebview) showing() bool {
	return addedWebviewAt(v.container) == v && !v.closed && !v.hidden
}
