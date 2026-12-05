//go:build linux

package linux

// The start of the shared native library in this process: the library is loaded through purego, the functions of each file of
// this package are bound to its symbols, and the main-thread functions and the callback table of the host (main_thread_linux.h,
// host_callbacks.h) are installed once before the first call of the library.
//
// Go code of the host runs on any thread, and the native library calls the host through `hostRunOnWorker`, so the worker
// function runs each task on the calling thread. `hostRunOnMain` runs a call of the library on the main thread, the thread that
// runs the default GLib main context: on that thread it runs the call at once, and on another thread it hands the call to the UI
// queue of the library and waits until the call returned.

import (
	"fmt"
	"sync"
	"unsafe"

	"github.com/ebitengine/purego"
	"golang.org/x/sys/unix"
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
	installMainThread(purego.NewCallback(runOnWorker), purego.NewCallback(runOnMain))
	var worker, main bool
	mainThreadInstalled(&worker, &main)
	if !worker || !main {
		return fmt.Errorf("the native library did not install the main-thread functions (worker %t, main %t)", worker, main)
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

// isMainThread reports whether the calling thread is the main thread of the process, whose thread identifier is the process
// identifier. A callback of the library runs on the thread that called it, so the answer names that thread.
func isMainThread() bool {
	return unix.Gettid() == unix.Getpid()
}

// runTask calls the task of the main-thread functions, a C function `void (*)(void *context)`.
func runTask(task, context uintptr) {
	purego.SyscallN(task, context)
}

// runOnWorker is the worker function of the library: the host has no worker thread of its own, so the task runs on the calling
// thread.
func runOnWorker(task, context uintptr) {
	runTask(task, context)
}

// runOnMain is the main function of the library: a call on the main thread runs at once; a call on another thread runs on the
// main thread through the UI queue while the caller waits. The library expects the call to have run when this function returns,
// and the UI queue runs each work once, so the wait ends only after the task ran.
func runOnMain(task, context uintptr) {
	if isMainThread() {
		runTask(task, context)
		return
	}
	ran := make(chan struct{})
	enqueue(func() {
		runTask(task, context)
		close(ran)
	})
	<-ran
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
