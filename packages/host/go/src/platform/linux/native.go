//go:build linux

package linux

// The start of the shared native library in this process: the library is loaded through purego, the functions of each file of
// this package are bound to its symbols, and the main-thread functions of the framework and the callback table of the host
// (main_thread_linux.h, host_callbacks.h) are installed once before the first call of the library.
//
// The framework owns the worker thread that runs Go code and installs its functions through InstallMainThread: the native library
// calls the host through `hostRunOnWorker`, which runs each task on that worker while the main thread waits, and runs a call on
// the main thread, the thread that runs the default GLib main context, through `hostRunOnMain`. No Go code runs on the main
// thread, because the collector of JavaScriptCore suspends it with a signal whose handler writes below the stack pointer of the
// interrupted code (docs/spec/hosts.md#main-thread-of-the-wails-host).

import (
	"fmt"
	"strings"
	"sync"
	"unsafe"

	"github.com/ebitengine/purego"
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
	installMainThread   func(worker, main uintptr)
	mainThreadInstalled func(worker, main *bool)
	callbacksInstall    func(table unsafe.Pointer) *byte
	uiEnqueue           func(context uintptr)
	free                func(pointer unsafe.Pointer)
	strdup              func(text string) *byte
)

func init() {
	bind("installMainThread", &installMainThread)
	bind("mainThreadInstalled", &mainThreadInstalled)
	bind("sp_host_callbacks_install", &callbacksInstall)
	bind("uiEnqueue", &uiEnqueue)
	bind("free", &free)
	bind("strdup", &strdup)
}

// mainThread holds the main-thread functions that the framework installed. bound records that the start bound the library, after
// which an installation passes its functions to the library at once.
var mainThread struct {
	sync.Mutex
	worker, main uintptr
	isWorker     func() bool
	bound        bool
}

// InstallMainThread installs the main-thread functions of the framework. worker and main are C functions
// `void (*)(void (*task)(void *context), void *context)`, which the library calls as `hostRunOnWorker` and `hostRunOnMain`
// (main_thread_linux.h), and isWorker is a C function `bool (*)(void)` that tells whether the calling thread is the worker. The
// framework adapter installs them before the start of the library, which passes worker and main to the library; an installation
// after the start passes them at once. A function of address 0 is not installed, and the start of the host fails with its name
// (RequireMainThread).
func InstallMainThread(worker, main, isWorker uintptr) {
	mainThread.Lock()
	defer mainThread.Unlock()
	mainThread.worker, mainThread.main = worker, main
	mainThread.isWorker = nil
	if isWorker != 0 {
		var query func() bool
		purego.RegisterFunc(&query, isWorker)
		mainThread.isWorker = query
	}
	if mainThread.bound {
		installMainThread(worker, main)
	}
}

// onWorker reports whether the calling thread is the worker of the framework. Without the worker query it reports an error,
// because a start without it fails (RequireMainThread).
func onWorker() (bool, error) {
	mainThread.Lock()
	query := mainThread.isWorker
	mainThread.Unlock()
	if query == nil {
		return false, missingMainThread([]string{"isWorker"})
	}
	return query(), nil
}

// missingMainThread is the error of a start without the main-thread functions that names lacks.
func missingMainThread(names []string) error {
	list := names[0]
	if len(names) > 1 {
		list = strings.Join(names[:len(names)-1], ", ") + " and " + names[len(names)-1]
	}
	return fmt.Errorf("main-thread functions are not installed: %s; the framework adapter installs them through InstallMainThread "+
		"of the Linux module before the start of the library", list)
}

// requireMainThread fails with the name of each main-thread function that the library or this package does not hold.
func requireMainThread() error {
	var worker, main bool
	mainThreadInstalled(&worker, &main)
	var missing []string
	if !worker {
		missing = append(missing, "hostRunOnWorker")
	}
	if !main {
		missing = append(missing, "hostRunOnMain")
	}
	mainThread.Lock()
	if mainThread.isWorker == nil {
		missing = append(missing, "isWorker")
	}
	mainThread.Unlock()
	if len(missing) == 0 {
		return nil
	}
	return missingMainThread(missing)
}

var (
	nativeOnce  sync.Once
	nativeError error
)

// ensureNative loads the library, binds the functions and installs the main-thread functions and the callback tables once; a
// failure of that start is the answer of every later call. The entry points of the start of the host call it (RequireMainThread,
// MonotonicNanos, ObserveActivity, ShowWindow, CheckDisplay), so no other function of the library runs before it.
func ensureNative() error {
	nativeOnce.Do(func() { nativeError = startNative() })
	return nativeError
}

func startNative() error {
	handle, err := purego.Dlopen(library, purego.RTLD_NOW|purego.RTLD_LOCAL)
	if err != nil {
		return fmt.Errorf("load the native library %s: %w", library, err)
	}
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
	mainThread.Lock()
	mainThread.bound = true
	installMainThread(mainThread.worker, mainThread.main)
	mainThread.Unlock()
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
