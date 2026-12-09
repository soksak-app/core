//go:build darwin

package darwin

// The Wails host runs no Go code on the main thread of AppKit: the framework adapter starts the main-thread protocol of the native
// library (main_thread_darwin.h) through StartMainThread on the main thread before the start of the host. The start installs the
// task entries of the protocol as `hostRunOnWorker` and `hostRunOnMain`, so the adapter installs no main-thread functions itself
// (docs/spec/hosts.md#main-thread-of-the-wails-host).

import (
	"errors"
	"runtime"
	"sync"

	"github.com/ebitengine/purego"

	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// MainThread holds the addresses of the functions of the main-thread protocol that the framework adapter passes to its framework.
type MainThread struct {
	// Call is the call hook (sp_main_thread_call) and Callback the callback hook (sp_main_thread_callback), which the adapter
	// installs as the handoffs of the purego fork.
	Call, Callback uintptr
	// Run is the run loop (sp_main_thread_run), which sends run to the shared application on the main thread, and IsWorker is the
	// worker query (sp_main_thread_is_worker).
	Run, IsWorker uintptr
}

var mainThreadStarted struct {
	sync.Mutex
	started bool
}

// mainThreadOfProcess reports whether the calling thread is the main thread of the process (pthread_main_np).
var mainThreadOfProcess = func() bool {
	library, err := purego.Dlopen("/usr/lib/libSystem.B.dylib", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		return false
	}
	var isMain func() int32
	purego.RegisterLibFunc(&isMain, library, "pthread_main_np")
	return isMain() == 1
}

// StartMainThread starts the main-thread protocol of the native library: it loads the library (NativeLibrary), records the calling
// thread as the main thread with call and enter, which finish a call and a callback that a hook received (syscallX and crosscall2
// of the purego fork), and starts the worker, a goroutine locked to its thread that runs the worker loop of the library until the
// process ends. The main goroutine calls it once, on the main thread, to which the application package of Wails locked it, before
// the start of the host. A call without call or enter, a second call and a call on another thread fail, because the library would
// end the process.
func StartMainThread(call, enter uintptr) (MainThread, error) {
	mainThreadStarted.Lock()
	defer mainThreadStarted.Unlock()
	if call == 0 || enter == 0 {
		return MainThread{}, errors.New("the main-thread protocol of the native library needs the call function and the enter function")
	}
	if mainThreadStarted.started {
		return MainThread{}, errors.New("the main-thread protocol of the native library is already started")
	}
	if !mainThreadOfProcess() {
		return MainThread{}, errors.New("the main-thread protocol of the native library starts on the main thread, and the calling thread is another thread")
	}
	library, err := NativeLibrary()
	if err != nil {
		return MainThread{}, err
	}
	var addresses MainThread
	var startAddress, workerAddress uintptr
	for _, each := range []struct {
		symbol  string
		address *uintptr
	}{
		{"sp_main_thread_call", &addresses.Call},
		{"sp_main_thread_callback", &addresses.Callback},
		{"sp_main_thread_run", &addresses.Run},
		{"sp_main_thread_is_worker", &addresses.IsWorker},
		{"sp_main_thread_start", &startAddress},
		{"sp_main_thread_worker_loop", &workerAddress},
	} {
		if *each.address, err = RequiredSymbol(library, each.symbol); err != nil {
			return MainThread{}, err
		}
	}
	var start func(call, enter uintptr)
	var workerLoop func()
	purego.RegisterFunc(&start, startAddress)
	purego.RegisterFunc(&workerLoop, workerAddress)
	start(call, enter)
	routine.Go("main-thread-worker", func() {
		// The goroutine holds its thread until the process ends: the worker loop does not return, and Go code that a step enters
		// runs on this goroutine.
		runtime.LockOSThread()
		workerLoop()
	})
	mainThreadStarted.started = true
	return addresses, nil
}
