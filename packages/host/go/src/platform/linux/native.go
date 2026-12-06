//go:build linux

package linux

// The start of the shared native library in this process: the library is loaded through purego, the functions of each file of
// this package are bound to its symbols, and the callback table of the host (host_callbacks.h) is installed once before the first
// call of the library.
//
// The main-thread protocol of the library (main_thread_linux.h) runs the Go code of the host on a worker: the framework adapter
// starts it through StartMainThread on the main thread before the start of the host, and the start installs the task entries of
// the protocol as `hostRunOnWorker`, which runs each task on the worker while the main thread waits, and `hostRunOnMain`, which
// runs a call on the main thread, the thread that runs the default GLib main context. No Go code runs on the main thread, because
// the collector of JavaScriptCore suspends it with a signal whose handler writes below the stack pointer of the interrupted code
// (docs/spec/hosts.md#main-thread-of-the-wails-host).

import (
	"errors"
	"fmt"
	"runtime"
	"sync"
	"unsafe"

	"github.com/ebitengine/purego"
	"golang.org/x/sys/unix"

	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// library is the soname of the shared native library. The dynamic loader finds it through the run path of the executable, which
// the build sets to the folder of the pkg-config package soksak-linux (docs/spec/hosts.md#linux-state).
const library = "libsoksak-linux.so"

// binding is a function variable of this package and the symbol of the library that it calls.
type binding struct {
	symbol   string
	function any
}

// bindings are the functions that the files of this package declare; startNative binds each of them.
var bindings []binding

// bind declares that function, a pointer to a function variable, calls symbol. Each file calls it in its init.
func bind(symbol string, function any) {
	bindings = append(bindings, binding{symbol: symbol, function: function})
}

var (
	mainThreadInstalled func(worker, main *bool)
	mainThreadStart     func(call, enter uintptr)
	mainThreadWorker    func()
	isWorker            func() bool
	callbacksInstall    func(table unsafe.Pointer) *byte
	uiEnqueue           func(context uintptr)
	free                func(pointer unsafe.Pointer)
	strdup              func(text string) *byte
)

func init() {
	bind("mainThreadInstalled", &mainThreadInstalled)
	bind("sp_main_thread_start", &mainThreadStart)
	bind("sp_main_thread_worker_loop", &mainThreadWorker)
	bind("sp_main_thread_is_worker", &isWorker)
	bind("sp_host_callbacks_install", &callbacksInstall)
	bind("uiEnqueue", &uiEnqueue)
	bind("free", &free)
	bind("strdup", &strdup)
}

// MainThread holds the addresses of the functions of the main-thread protocol that the framework adapter passes to its
// framework (main_thread_linux.h).
type MainThread struct {
	// Call is the call hook (sp_main_thread_call) and Callback the callback hook (sp_main_thread_callback), which the adapter
	// installs as the handoffs of the purego fork.
	Call, Callback uintptr
	// Run is the run loop (sp_main_thread_run), which runs the loop of the framework on the main thread, and IsWorker is the worker
	// query (sp_main_thread_is_worker).
	Run, IsWorker uintptr
}

// mainThreadStarted records that StartMainThread started the protocol.
var mainThreadStarted struct {
	sync.Mutex
	started bool
}

// StartMainThread starts the main-thread protocol of the native library: it starts the library, records the calling thread as
// the main thread with call and enter, which finish a call and a callback that a hook received (syscallX and crosscall2 of the
// purego fork), and starts the worker, a goroutine locked to its thread that runs the worker loop of the library until the process
// ends. The main goroutine calls it once, on the main thread, to which it is locked, before the start of the host. A second call
// and a call on another thread fail, because the library would end the process.
func StartMainThread(call, enter uintptr) (MainThread, error) {
	mainThreadStarted.Lock()
	defer mainThreadStarted.Unlock()
	if mainThreadStarted.started {
		return MainThread{}, errors.New("the main-thread protocol of the native library is already started")
	}
	if unix.Gettid() != unix.Getpid() {
		return MainThread{}, errors.New("the main-thread protocol of the native library starts on the main thread, and the calling thread is another thread")
	}
	if call == 0 || enter == 0 {
		return MainThread{}, errors.New("the main-thread protocol of the native library needs the call function and the enter function")
	}
	if err := ensureNative(); err != nil {
		return MainThread{}, err
	}
	var addresses MainThread
	for _, each := range []struct {
		symbol  string
		address *uintptr
	}{
		{"sp_main_thread_call", &addresses.Call},
		{"sp_main_thread_callback", &addresses.Callback},
		{"sp_main_thread_run", &addresses.Run},
		{"sp_main_thread_is_worker", &addresses.IsWorker},
	} {
		address, err := purego.Dlsym(nativeLibrary, each.symbol)
		if err != nil {
			return MainThread{}, fmt.Errorf("native API %s: %w", each.symbol, err)
		}
		*each.address = address
	}
	mainThreadStart(call, enter)
	routine.Go("main-thread-worker", func() {
		// The goroutine holds its thread until the process ends: the worker loop does not return, and Go code that a step enters
		// runs on this goroutine.
		runtime.LockOSThread()
		mainThreadWorker()
	})
	mainThreadStarted.started = true
	return addresses, nil
}

// onWorker reports whether the calling thread is the worker of the main-thread protocol. It is a variable, so a test answers as
// the worker would.
var onWorker = func() bool { return isWorker() }

// requireMainThread fails with the name of each main-thread function that the library does not hold.
func requireMainThread() error {
	var worker, main bool
	mainThreadInstalled(&worker, &main)
	return missingMainThread(worker, main)
}

// missingMainThread is the error of a start without the main-thread functions of the library that are not installed, or nil
// when both are.
func missingMainThread(worker, main bool) error {
	var list string
	switch {
	case worker && main:
		return nil
	case !worker && !main:
		list = "hostRunOnWorker and hostRunOnMain"
	case !worker:
		list = "hostRunOnWorker"
	default:
		list = "hostRunOnMain"
	}
	return fmt.Errorf("main-thread functions are not installed: %s; the framework adapter starts the main-thread protocol of the "+
		"native library through StartMainThread of the Linux module before the start of the host", list)
}

var (
	nativeOnce  sync.Once
	nativeError error
)

// ensureNative loads the library, binds the functions and installs the callback tables once; a
// failure of that start is the answer of every later call. The entry points of the start of the host call it (RequireMainThread,
// MonotonicNanos, ObserveActivity, ShowWindow, CheckDisplay), so no other function of the library runs before it.
func ensureNative() error {
	nativeOnce.Do(func() { nativeError = startNative() })
	return nativeError
}

// nativeLibrary is the handle of the library that the start loaded.
var nativeLibrary uintptr

func startNative() error {
	handle, err := purego.Dlopen(library, purego.RTLD_NOW|purego.RTLD_LOCAL)
	if err != nil {
		return fmt.Errorf("load the native library %s: %w", library, err)
	}
	nativeLibrary = handle
	for _, each := range bindings {
		address, err := purego.Dlsym(handle, each.symbol)
		if err != nil {
			return fmt.Errorf("native API %s: %w", each.symbol, err)
		}
		if address == 0 {
			return fmt.Errorf("native API %s: the symbol has a null address", each.symbol)
		}
		purego.RegisterFunc(each.function, address)
	}
	if err := installCallbacks(); err != nil {
		return err
	}
	for _, install := range nativeProfiles {
		if err := install(); err != nil {
			return err
		}
	}
	return nil
}

// nativeProfiles are the installations that a build adds to the start, such as the diagnostic callback table of a diagnostic
// build (native_diagnostics.go).
var nativeProfiles []func() error

// installed reads the answer of a table installation: nil is success, and an error is a static text of the library.
func installed(table string, failure *byte) error {
	if failure == nil {
		return nil
	}
	return fmt.Errorf("%s: %s", table, goString(failure))
}

// goString copies a NUL-terminated text of the library.
func goString(text *byte) string {
	if text == nil {
		return ""
	}
	length := 0
	for *(*byte)(unsafe.Add(unsafe.Pointer(text), length)) != 0 {
		length++
	}
	return string(unsafe.Slice(text, length))
}

// ownedText takes a text of the library, which the caller frees with free. A failure without a text is a defect of the library,
// which the returned text names.
func ownedText(text *byte) string {
	if text == nil {
		return "the native library reported a failure without its error text"
	}
	defer free(unsafe.Pointer(text))
	return goString(text)
}

// abortArrival ends the process for a callback that the library delivered although this package started no operation that
// delivers it; the library ends the process in the same way for a call of an operation that it does not implement.
func abortArrival(name string) {
	panic("native callback " + name + " arrived, but the Linux module of the Go host started no operation that delivers it")
}

// menuSelected receives an item of the menu bar of the library (the callback menu_selected), which only the gpuikit host installs
// (menu_bar.h); the Go hosts show their menus through their frameworks, so an arrival is a defect of the binding.
func menuSelected(id *byte) {
	abortArrival("menu_selected")
}
