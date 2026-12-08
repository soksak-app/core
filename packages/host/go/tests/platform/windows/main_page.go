//go:build windows

package windows

import (
	"errors"
	"fmt"
	"net/url"
	"os"
	"path/filepath"
	"runtime"
	"syscall"
	"testing"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	windowsplatform "github.com/soksak-app/core/packages/host/go/src/platform/windows"
	"github.com/wailsapp/go-webview2/pkg/combridge"
	"github.com/wailsapp/go-webview2/webviewloader"
	sys "golang.org/x/sys/windows"
)

// The main page of a test window is the WebView2 that a framework gives its window: the interface creates it as Wails and mygo create
// theirs, gives it to the platform with SetWebview and registers it with SetMainWebview. WebView2 has no loader in the system, so the
// environment comes from the loader of go-webview2 (webviewloader), which finds the installed WebView2 Runtime as WebView2Loader.dll
// does; the completion handlers of the controller and of the navigation are COM objects of its combridge.

// The vtable slots of the WebView2 interfaces that the interface calls (WebView2.h).
const (
	slotAddRef                           = 1
	slotRelease                          = 2
	environmentCreateController          = 3
	controllerPutBounds                  = 6
	controllerClose                      = 24
	controllerGetCoreWebView2            = 25
	webviewNavigate                      = 5
	webviewAddNavigationCompleted        = 15
	webviewRemoveNavigationCompleted     = 16
	webviewGetBrowserProcessID           = 37
	navigationCompletedArgsGetIsSuccess  = 3
	navigationCompletedArgsGetWebError   = 4
	webviewAddWebMessageReceived         = 34
	webviewRemoveWebMessageReceived      = 35
	webMessageArgsTryGetWebMessageAsText = 5
)

// controllerCompletion is ICoreWebView2CreateCoreWebView2ControllerCompletedHandler.
type controllerCompletion interface {
	combridge.IUnknown
	ControllerCompleted(result uintptr, controller unsafe.Pointer) uintptr
}

// navigationCompletion is ICoreWebView2NavigationCompletedEventHandler.
type navigationCompletion interface {
	combridge.IUnknown
	NavigationCompleted(sender, args unsafe.Pointer) uintptr
}

// messageReceived is ICoreWebView2WebMessageReceivedEventHandler.
type messageReceived interface {
	combridge.IUnknown
	MessageReceived(sender, args unsafe.Pointer) uintptr
}

func init() {
	combridge.RegisterVTable[combridge.IUnknown, messageReceived]("{57213f19-00e6-49fa-8e07-898ea01ecbd2}",
		func(this uintptr, sender, args unsafe.Pointer) uintptr {
			return combridge.Resolve[messageReceived](this).MessageReceived(sender, args)
		})
	combridge.RegisterVTable[combridge.IUnknown, controllerCompletion]("{6c4819f3-c9b7-4260-8127-c9f5bde7f68c}",
		func(this, result uintptr, controller unsafe.Pointer) uintptr {
			return combridge.Resolve[controllerCompletion](this).ControllerCompleted(result, controller)
		})
	combridge.RegisterVTable[combridge.IUnknown, navigationCompletion]("{d33a35bf-1c49-4f98-93ab-006e0533fe1c}",
		func(this uintptr, sender, args unsafe.Pointer) uintptr {
			return combridge.Resolve[navigationCompletion](this).NavigationCompleted(sender, args)
		})
}

// webview2 is the WebView2 state of the interface. The main thread alone reads and writes it, because WebView2 belongs to the thread
// that created its environment.
var webview2 struct {
	// folder is the user data folder of the environment, a temporary folder of the test process.
	folder string
	// environment is the ICoreWebView2Environment that every main page of the process shares, 0 before it was created; creating tells
	// that its creation runs, and waiting holds the pages that wait for it.
	environment unsafe.Pointer
	creating    bool
	waiting     []func(environment unsafe.Pointer, err error)
	// browsers holds a handle of each browser process that ran a page, which EndNativeTest waits for.
	browsers map[uint32]sys.Handle
	// holder is the controller in a hidden window of the interface that keeps the browser process from the creation of the
	// environment to EndNativeTest: WebView2 ends a browser process 6 to 8 seconds after its last controller closed, and a page that
	// comes meanwhile starts a second browser process.
	holder *mainPageView
	// pages holds the main page of each window.
	pages map[uintptr]*mainPageView
}

// mainPageView is the WebView2 of the main page of one window.
type mainPageView struct {
	window           uintptr
	address          string
	controller, core unsafe.Pointer
	completion       *combridge.ComObject[controllerCompletion]
	navigation       *combridge.ComObject[navigationCompletion]
	navigationToken  int64
	// messages receives the string messages of the page in their order, which received subscribes to with receivedToken. A message
	// that finds the channel full is dropped and written to the standard error.
	messages      chan string
	received      *combridge.ComObject[messageReceived]
	receivedToken int64
	// loaded receives the end of the first navigation or the failure of the creation, once.
	loaded chan error
	// browser is the browser process that runs the page, 0 before its controller came.
	browser uint32
	// held tells that the view is the holder of the browser process, which loads nothing and which the platform does not hold.
	held bool
	// given tells that the platform holds the web view (SetWebview), and closed that the test ended the page before its controller came.
	given, closed bool
}

// fixturesFolder is the folder of the page fixtures of the interface, beside this file.
func fixturesFolder() (string, error) {
	_, file, _, ok := runtime.Caller(0)
	if !ok {
		return "", errors.New("the folder of the page fixtures is unknown: the runtime names no file of the interface")
	}
	return filepath.Join(filepath.Dir(file), "fixtures"), nil
}

// mainPage gives window the main web view that a framework gives its window: a WebView2 that fills the client area and has loaded the
// page fixture of tests/platform/windows/fixtures, named by its file name, registered as the main web view of the window. The web view
// closes before the window at the end of the test. The creation and the registration run through onMain, and the wait for the load
// runs on the goroutine of the test, because the main thread delivers the completions of WebView2.
func mainPage(t testing.TB, onMain func(func()), window platform.Window, fixture string) platform.Window {
	t.Helper()
	folder, err := fixturesFolder()
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(folder, fixture)
	if _, err := os.Stat(path); err != nil {
		t.Fatalf("the page fixture %s: %v", fixture, err)
	}
	address := (&url.URL{Scheme: "file", Path: "/" + filepath.ToSlash(path)}).String()
	view := &mainPageView{window: uintptr(window), address: address, loaded: make(chan error, 1), messages: make(chan string, 64)}
	onMain(func() { view.create() })
	t.Cleanup(func() {
		var err error
		onMain(func() { err = view.close() })
		if err != nil {
			t.Errorf("the main web view of the native test window was not closed: %v", err)
		}
	})
	// NavigationCompleted of the page, or a failure of its creation, ends the wait; the time limit of the test runner bounds a WebView2
	// that never answers.
	if err := <-view.loaded; err != nil {
		t.Fatalf("the main page %s of the native test window did not load: %v", fixture, err)
	}
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	var registered error
	onMain(func() { registered = system.SetMainWebview(window) })
	if registered != nil {
		t.Fatalf("the main web view of the native test window was not registered: %v", registered)
	}
	return window
}

// finish delivers the end of the load once.
func (v *mainPageView) finish(err error) {
	select {
	case v.loaded <- err:
	default:
	}
}

// create starts the creation of the controller of the page in the shared environment. It runs on the main thread.
func (v *mainPageView) create() {
	if webview2.pages == nil {
		webview2.pages = map[uintptr]*mainPageView{}
	}
	if webview2.pages[v.window] != nil {
		v.finish(fmt.Errorf("the window %#x has a main page already", v.window))
		return
	}
	webview2.pages[v.window] = v
	withEnvironment(func(environment unsafe.Pointer, err error) {
		if err != nil {
			v.finish(err)
			return
		}
		if v.closed {
			return
		}
		v.completion = combridge.New[controllerCompletion](v)
		if result := comCall(environment, environmentCreateController, v.window, v.completion.Ref()); failed(result) {
			v.finish(resultError("CreateCoreWebView2Controller", result))
		}
	})
}

// environmentCompletion receives the environment of the loader.
type environmentCompletion struct{}

// EnvironmentCompleted keeps the environment and hands it to the pages that wait for it. It runs on the main thread.
func (environmentCompletion) EnvironmentCompleted(result webviewloader.HRESULT, environment *webviewloader.ICoreWebView2Environment) webviewloader.HRESULT {
	webview2.creating = false
	waiting := webview2.waiting
	webview2.waiting = nil
	var err error
	if result < 0 || environment == nil {
		err = fmt.Errorf("the WebView2 environment was not created: HRESULT %#08x", uint32(result))
	} else {
		environment.AddRef()
		webview2.environment = unsafe.Pointer(environment)
		err = holdBrowser()
	}
	for _, wait := range waiting {
		wait(webview2.environment, err)
	}
	return 0
}

// holdBrowser creates the holder of the browser process: a controller in a hidden window of the interface. It runs on the main thread.
func holdBrowser() error {
	window, err := createWindow(1, 1, wsPopup, false)
	if err != nil {
		return fmt.Errorf("the window of the holder of the WebView2 browser process: %w", err)
	}
	holder := &mainPageView{window: window, held: true, loaded: make(chan error, 1)}
	webview2.holder = holder
	holder.completion = combridge.New[controllerCompletion](holder)
	if result := comCall(webview2.environment, environmentCreateController, window, holder.completion.Ref()); failed(result) {
		return resultError("CreateCoreWebView2Controller of the holder of the browser process", result)
	}
	return nil
}

// withEnvironment runs ready with the shared environment, at once when it exists and otherwise when its creation ends. It runs on the
// main thread.
func withEnvironment(ready func(environment unsafe.Pointer, err error)) {
	if webview2.environment != nil {
		ready(webview2.environment, nil)
		return
	}
	webview2.waiting = append(webview2.waiting, ready)
	if webview2.creating {
		return
	}
	if webview2.folder == "" {
		folder, err := os.MkdirTemp("", "soksak-test-webview2-")
		if err != nil {
			webview2.waiting = nil
			ready(nil, fmt.Errorf("the user data folder of WebView2: %w", err))
			return
		}
		webview2.folder = folder
	}
	// WebView2 runs in a single-threaded apartment of the thread that creates it, as a framework initializes COM on its UI thread. A
	// thread that holds that apartment already answers S_FALSE, which CoInitializeEx returns without an error.
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil {
		waiting := webview2.waiting
		webview2.waiting = nil
		for _, wait := range waiting {
			wait(nil, fmt.Errorf("the COM apartment of the main thread: %w", err))
		}
		return
	}
	webview2.creating = true
	if err := webviewloader.CreateCoreWebView2EnvironmentWithOptions(environmentCompletion{},
		webviewloader.WithUserDataFolder(webview2.folder)); err != nil {
		webview2.creating = false
		waiting := webview2.waiting
		webview2.waiting = nil
		for _, wait := range waiting {
			wait(nil, fmt.Errorf("the WebView2 environment was not created: %w", err))
		}
	}
}

// ControllerCompleted fills the client area of the window with the new controller, gives it to the platform and navigates it to the
// fixture. It runs on the main thread.
func (v *mainPageView) ControllerCompleted(result uintptr, controller unsafe.Pointer) uintptr {
	if failed(result) || controller == nil {
		v.finish(resultError("the controller of the main page was not created", result))
		return 0
	}
	// The page holds the controller until it closes.
	comCall(controller, slotAddRef)
	v.controller = controller
	if v.closed {
		v.release()
		return 0
	}
	if err := v.start(); err != nil {
		v.finish(err)
		if v.held {
			fmt.Fprintf(os.Stderr, "the holder of the WebView2 browser process did not start: %v\n", err)
		}
	}
	return 0
}

func (v *mainPageView) start() error {
	var core unsafe.Pointer
	if result := comCall(v.controller, controllerGetCoreWebView2, uintptr(unsafe.Pointer(&core))); failed(result) || core == nil {
		return resultError("get_CoreWebView2", result)
	}
	v.core = core
	if result := comCall(core, webviewGetBrowserProcessID, uintptr(unsafe.Pointer(&v.browser))); failed(result) {
		return resultError("get_BrowserProcessId", result)
	}
	if _, known := webview2.browsers[v.browser]; !known {
		// The handle is opened while the page runs in the process, so the process exists and its identifier names no later process.
		process, err := sys.OpenProcess(sys.SYNCHRONIZE, false, v.browser)
		if err != nil {
			return fmt.Errorf("the browser process %d of WebView2: %w", v.browser, err)
		}
		if webview2.browsers == nil {
			webview2.browsers = map[uint32]sys.Handle{}
		}
		webview2.browsers[v.browser] = process
		fmt.Fprintf(os.Stderr, "the native test interface holds the WebView2 browser process %d\n", v.browser)
	}
	if v.held {
		v.finish(nil)
		return nil
	}
	if err := v.fill(); err != nil {
		return err
	}
	system, err := platform.Current()
	if err != nil {
		return err
	}
	holder, ok := system.(platform.WebviewHolder)
	if !ok {
		return errors.New("the platform of Windows holds no web view of a framework")
	}
	window := v.window
	if err := holder.SetWebview(platform.Window(window), core, v.controller, func() {
		fmt.Fprintf(os.Stderr, "the process of the main page of the native test window %#x ended\n", window)
		// A page whose process ended before NavigationCompleted never loads, so its end ends the wait for the load.
		v.finish(fmt.Errorf("the process of the main page of the native test window %#x ended", window))
	}); err != nil {
		return err
	}
	v.given = true
	v.navigation = combridge.New[navigationCompletion](v)
	if result := comCall(core, webviewAddNavigationCompleted, v.navigation.Ref(), uintptr(unsafe.Pointer(&v.navigationToken))); failed(result) {
		return resultError("add_NavigationCompleted", result)
	}
	v.received = combridge.New[messageReceived](v)
	if result := comCall(core, webviewAddWebMessageReceived, v.received.Ref(), uintptr(unsafe.Pointer(&v.receivedToken))); failed(result) {
		return resultError("add_WebMessageReceived", result)
	}
	address, err := sys.UTF16PtrFromString(v.address)
	if err != nil {
		return err
	}
	if result := comCall(core, webviewNavigate, uintptr(unsafe.Pointer(address))); failed(result) {
		return resultError("Navigate "+v.address, result)
	}
	return nil
}

// NavigationCompleted ends the wait for the load with the answer of the first navigation. It runs on the main thread.
func (v *mainPageView) NavigationCompleted(_, args unsafe.Pointer) uintptr {
	var success int32
	if result := comCall(args, navigationCompletedArgsGetIsSuccess, uintptr(unsafe.Pointer(&success))); failed(result) {
		v.finish(resultError("get_IsSuccess", result))
		return 0
	}
	if success != 0 {
		v.finish(nil)
		return 0
	}
	var status int32
	if result := comCall(args, navigationCompletedArgsGetWebError, uintptr(unsafe.Pointer(&status))); failed(result) {
		v.finish(resultError("get_WebErrorStatus", result))
		return 0
	}
	v.finish(fmt.Errorf("the navigation to %s failed with the web error status %d", v.address, status))
	return 0
}

// MessageReceived gives the string message of the page to messages; a message that is not a string is given as the failure of its
// read. It runs on the main thread.
func (v *mainPageView) MessageReceived(_, args unsafe.Pointer) uintptr {
	var text *uint16
	message := ""
	if result := comCall(args, webMessageArgsTryGetWebMessageAsText, uintptr(unsafe.Pointer(&text))); failed(result) {
		message = fmt.Sprintf("a message that is not a string: %v", resultError("TryGetWebMessageAsString", result))
	} else {
		message = sys.UTF16PtrToString(text)
		sys.CoTaskMemFree(unsafe.Pointer(text))
	}
	select {
	case v.messages <- message:
	default:
		fmt.Fprintf(os.Stderr, "the main page of the native test window %#x dropped the message %q: no test reads its messages\n", v.window, message)
	}
	return 0
}

// fill sets the bounds of the controller to the client area of the window, in pixels, the bounds mode of a new controller.
func (v *mainPageView) fill() error {
	var client rect
	if got, _, err := procGetClientRect.Call(v.window, uintptr(unsafe.Pointer(&client))); got == 0 {
		return fmt.Errorf("GetClientRect %#x: %w", v.window, err)
	}
	// A RECT goes by value as the calling convention of the architecture passes it: by the address of a copy on amd64, and in two
	// registers on arm64, whose composites of at most 16 bytes go in registers.
	var result uintptr
	switch runtime.GOARCH {
	case "amd64":
		result = comCall(v.controller, controllerPutBounds, uintptr(unsafe.Pointer(&client)))
	case "arm64":
		words := (*[2]uintptr)(unsafe.Pointer(&client))
		result = comCall(v.controller, controllerPutBounds, words[0], words[1])
	default:
		return fmt.Errorf("a RECT by value is not known on %s", runtime.GOARCH)
	}
	if failed(result) {
		return resultError("put_Bounds", result)
	}
	return nil
}

// resize makes the main page of window follow a change of the size of its client area, as the framework does at WM_SIZE. It runs on
// the main thread, in the window procedure of the test windows.
func resize(window uintptr) {
	view := webview2.pages[window]
	if view == nil || view.controller == nil || view.closed {
		return
	}
	if err := view.fill(); err != nil {
		fmt.Fprintf(os.Stderr, "the main page of the native test window %#x did not follow its size: %v\n", window, err)
	}
}

// close ends the main page: the platform releases it, and the controller closes. It runs on the main thread.
func (v *mainPageView) close() error {
	v.closed = true
	delete(webview2.pages, v.window)
	var err error
	if v.given {
		system, currentErr := platform.Current()
		if currentErr != nil {
			err = currentErr
		} else if holder, ok := system.(platform.WebviewHolder); ok {
			holder.EndWebview(platform.Window(v.window))
		}
	}
	if v.core != nil && v.navigation != nil {
		if result := comCall(v.core, webviewRemoveNavigationCompleted, uintptr(v.navigationToken)); failed(result) {
			err = errors.Join(err, resultError("remove_NavigationCompleted", result))
		}
	}
	if v.core != nil && v.received != nil {
		if result := comCall(v.core, webviewRemoveWebMessageReceived, uintptr(v.receivedToken)); failed(result) {
			err = errors.Join(err, resultError("remove_WebMessageReceived", result))
		}
	}
	if v.controller != nil {
		if result := comCall(v.controller, controllerClose); failed(result) {
			err = errors.Join(err, resultError("Close", result))
		}
	}
	v.release()
	return err
}

// release releases the COM objects that the page holds.
func (v *mainPageView) release() {
	if v.core != nil {
		comCall(v.core, slotRelease)
		v.core = nil
	}
	if v.controller != nil {
		comCall(v.controller, slotRelease)
		v.controller = nil
	}
	if v.navigation != nil {
		v.navigation.Close()
		v.navigation = nil
	}
	if v.received != nil {
		v.received.Close()
		v.received = nil
	}
	if v.completion != nil {
		v.completion.Close()
		v.completion = nil
	}
}

// endWebview2 releases the shared environment once every main page closed, waits until its browser process ended, so no process of
// WebView2 outlives the test process, and removes the user data folder. onMain runs the release on the main thread.
func endWebview2(onMain func(func())) error {
	var processes []sys.Handle
	// pids are the identifiers of the browser processes in the order of processes, which the wait names.
	var pids []uint32
	var folder string
	var err error
	// A native web view that closed before WebView2 gave its controller receives it in a later turn and closes it then. The answer
	// of WebView2 is the event; the time limit of the test runner bounds a WebView2 that never answers.
	created := make(chan struct{})
	onMain(func() { windowsplatform.AfterNativeWebviewsCreated(func() { close(created) }) })
	<-created
	onMain(func() {
		folder = webview2.folder
		switch {
		case webview2.creating:
			err = errors.New("the WebView2 environment is still being created")
			return
		case len(webview2.pages) != 0:
			err = fmt.Errorf("%d main pages are still open", len(webview2.pages))
			return
		}
		// A controller of a native web view keeps the browser process running as a main page does.
		if creating, open := windowsplatform.NativeWebviewControllers(); creating != 0 || open != 0 {
			err = fmt.Errorf("%d controllers of native web views are being created and %d are open", creating, open)
			return
		}
		if holder := webview2.holder; holder != nil {
			webview2.holder = nil
			err = errors.Join(holder.close(), destroyWindow(holder.window))
		}
		if webview2.environment != nil {
			comCall(webview2.environment, slotRelease)
			webview2.environment = nil
		}
		for pid, process := range webview2.browsers {
			processes = append(processes, process)
			pids = append(pids, pid)
		}
		webview2.browsers, webview2.folder = nil, ""
	})
	defer func() {
		for _, process := range processes {
			sys.CloseHandle(process)
		}
	}()
	if err != nil {
		return err
	}
	// The wait runs once for each test process, after the holder closed. The signal of the handle of a browser process is the event of
	// its end, so the wait has no bound of its own: the time limit of the test runner reports a process that stays, and the identifiers
	// written before the wait name it.
	fmt.Fprintf(os.Stderr, "the native test interface waits for the end of the WebView2 browser processes %v\n", pids)
	closed := time.Now()
	for index, process := range processes {
		event, waitErr := sys.WaitForSingleObject(process, sys.INFINITE)
		if waitErr != nil {
			return fmt.Errorf("the wait for the browser process %d of WebView2: %w", pids[index], waitErr)
		}
		if event != sys.WAIT_OBJECT_0 {
			return fmt.Errorf("the wait for the browser process %d of WebView2 answered %#x", pids[index], event)
		}
	}
	fmt.Fprintf(os.Stderr, "the WebView2 browser processes %v ended %s after the holder closed\n", pids, time.Since(closed).Round(time.Millisecond))
	if folder == "" {
		return nil
	}
	if err := os.RemoveAll(folder); err != nil {
		return fmt.Errorf("the user data folder of WebView2: %w", err)
	}
	return nil
}

// comCall calls slot of the vtable of object. An argument that converts a pointer to a uintptr in the call moves its object to the heap,
// because a callback of COM into Go may grow and move the stack of the caller during the call.
//
//go:uintptrescapes
func comCall(object unsafe.Pointer, slot int, args ...uintptr) uintptr {
	vtable := readAddress(uintptr(object))
	method := readAddress(vtable + uintptr(slot)*unsafe.Sizeof(uintptr(0)))
	// default: a COM method reports its failure in the HRESULT that it returns, which every caller checks, not through GetLastError.
	result, _, _ := syscall.SyscallN(method, append([]uintptr{uintptr(object)}, args...)...)
	return result
}

// readAddress reads the address-sized value at address. The address is memory of COM and not of Go, so Go never turns it into a
// pointer: the system copies the value into a variable of Go.
func readAddress(address uintptr) uintptr {
	var value uintptr
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&value)), address, unsafe.Sizeof(value))
	return value
}

// failed tells whether an HRESULT is a failure.
func failed(result uintptr) bool { return int32(uint32(result)) < 0 }

// resultError names the failure of an HRESULT.
func resultError(name string, result uintptr) error {
	return fmt.Errorf("%s: HRESULT %#08x", name, uint32(result))
}
