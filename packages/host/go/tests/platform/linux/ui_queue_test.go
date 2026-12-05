//go:build linux

package linux

// The UI queue of the Linux module (src/platform/linux/ui_queue.go) against the UI queue of the native library on the default GLib
// main context, which the main goroutine of the test runs on the main thread.

import (
	"bufio"
	"fmt"
	"os"
	"reflect"
	"runtime"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"unsafe"

	"github.com/ebitengine/purego"
	"golang.org/x/sys/unix"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// ranWork is one run of an enqueued work: its index and whether it ran on the main thread.
type ranWork struct {
	index  int
	onMain bool
}

// The work that a test goroutine enqueues runs once on the main thread, in the order of the enqueues.
// contract: platform.linux.ui-queue-runs-on-the-main-thread-in-order
func TestEnqueuedWorkRunsOnTheMainThreadInItsOrder(t *testing.T) {
	system := current(t)
	ran := make(chan ranWork, 3)
	for index := range 3 {
		if err := system.EnqueueUI(func() { ran <- ranWork{index, unix.Gettid() == unix.Getpid()} }); err != nil {
			t.Fatal(err)
		}
	}
	var got []ranWork
	for range 3 {
		got = append(got, <-ran)
	}
	want := []ranWork{{0, true}, {1, true}, {2, true}}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("the work ran as %v, want the three enqueues in order on the main thread", got)
	}
}

// The functions of the JavaScriptCore C API of WebKitGTK that the collection test calls.
var (
	jsGlobalContextCreate         func(class uintptr) uintptr
	jsGlobalContextRelease        func(context uintptr)
	jsEvaluateScript              func(context, script, this, url uintptr, line int32, exception uintptr) uintptr
	jsValueToBoolean              func(context, value uintptr) bool
	jsStringCreateWithUTF8CString func(text string) uintptr
	jsStringRelease               func(text uintptr)
	javaScriptCore                = sync.OnceValue(loadJavaScriptCore)
)

// loadJavaScriptCore binds the functions of the JavaScriptCore library of WebKitGTK 4.1, which WebKitGTK loads in the process of
// the host.
func loadJavaScriptCore() error {
	library, err := purego.Dlopen("libjavascriptcoregtk-4.1.so.0", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		return fmt.Errorf("load libjavascriptcoregtk-4.1.so.0: %w", err)
	}
	purego.RegisterLibFunc(&jsGlobalContextCreate, library, "JSGlobalContextCreate")
	purego.RegisterLibFunc(&jsGlobalContextRelease, library, "JSGlobalContextRelease")
	purego.RegisterLibFunc(&jsEvaluateScript, library, "JSEvaluateScript")
	purego.RegisterLibFunc(&jsValueToBoolean, library, "JSValueToBoolean")
	purego.RegisterLibFunc(&jsStringCreateWithUTF8CString, library, "JSStringCreateWithUTF8CString")
	purego.RegisterLibFunc(&jsStringRelease, library, "JSStringRelease")
	return nil
}

// evaluate runs script in context and returns its value, or 0 when the script threw.
func evaluate(context uintptr, script string) uintptr {
	text := jsStringCreateWithUTF8CString(script)
	defer jsStringRelease(text)
	return jsEvaluateScript(context, text, 0, 0, 1, 0)
}

// mainThreadStack returns the lowest and the highest address of the mapping of the stack of the main thread, which /proc/self/maps
// names [stack] (proc_pid_maps(5)).
func mainThreadStack() (low, high uintptr, err error) {
	maps, err := os.Open("/proc/self/maps")
	if err != nil {
		return 0, 0, err
	}
	defer maps.Close()
	lines := bufio.NewScanner(maps)
	for lines.Scan() {
		fields := strings.Fields(lines.Text())
		if len(fields) < 6 || fields[5] != "[stack]" {
			continue
		}
		start, end, found := strings.Cut(fields[0], "-")
		if !found {
			return 0, 0, fmt.Errorf("the [stack] line of /proc/self/maps has the range %q", fields[0])
		}
		lowest, err := strconv.ParseUint(start, 16, 64)
		if err != nil {
			return 0, 0, err
		}
		highest, err := strconv.ParseUint(end, 16, 64)
		if err != nil {
			return 0, 0, err
		}
		return uintptr(lowest), uintptr(highest), nil
	}
	if err := lines.Err(); err != nil {
		return 0, 0, err
	}
	return 0, 0, fmt.Errorf("/proc/self/maps has no [stack] mapping")
}

// onMain runs work as one step of the UI queue and returns its error, as the host runs the calls that need the main thread.
func onMain(system platform.Platform, work func() error) error {
	result := make(chan error, 1)
	if err := system.EnqueueUI(func() { result <- work() }); err != nil {
		return err
	}
	return <-result
}

// collectionsInStep is the number of collections that a step on the main thread waits for while it runs Go code.
const collectionsInStep = 3

// The Linux worker function runs the Go code of a step on the main thread, on the goroutine stack that the Go heap holds below the
// stack of the main thread, and a collection of a JavaScriptCore VM on another thread during that code keeps the process
// (docs/spec/hosts.md, main thread of the Wails host): the main thread took the lock of the VM first, so the collector suspends it
// and scans its stack from its stack pointer, and it bounds a stack pointer below the stack of the thread by the end of that stack.
// A collection is a WeakRef whose target the VM cleared between two evaluations; only an evaluation round that started and ended
// while the step ran counts.
// contract: platform.linux.collection-during-main-thread-go-code-keeps-the-process
func TestACollectionDuringGoCodeOnTheMainThreadKeepsTheProcess(t *testing.T) {
	system := current(t)
	if err := javaScriptCore(); err != nil {
		t.Fatal(err)
	}
	low, high, err := mainThreadStack()
	if err != nil {
		t.Fatal(err)
	}
	// The lock that the evaluation of the main thread takes adds the main thread to the threads of the VM.
	var context uintptr
	if err := onMain(system, func() error {
		context = jsGlobalContextCreate(0)
		if context == 0 {
			return fmt.Errorf("JSGlobalContextCreate returned no context")
		}
		if evaluate(context, "globalThis.objects = 0") == 0 {
			return fmt.Errorf("the main thread could not evaluate a script")
		}
		return nil
	}); err != nil {
		t.Fatal(err)
	}
	defer func() {
		if err := onMain(system, func() error { jsGlobalContextRelease(context); return nil }); err != nil {
			t.Error(err)
		}
	}()
	var stepRunning, stop atomic.Bool
	var collections atomic.Int64
	collector := make(chan error, 1)
	go func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		for !stop.Load() {
			running := stepRunning.Load()
			if evaluate(context, "globalThis.watched = new WeakRef({})") == 0 {
				collector <- fmt.Errorf("the collector thread could not create a WeakRef")
				return
			}
			evaluate(context, "for (let index = 0; index < 100000; index++) globalThis.objects = {index}")
			cleared := evaluate(context, "globalThis.watched.deref() === undefined")
			if cleared == 0 {
				collector <- fmt.Errorf("the collector thread could not read the WeakRef")
				return
			}
			if running && stepRunning.Load() && jsValueToBoolean(context, cleared) {
				collections.Add(1)
			}
		}
		collector <- nil
	}()
	type stepFacts struct {
		onMain        bool
		stackPointer  uintptr
		collectionsIn int64
	}
	var facts stepFacts
	err = onMain(system, func() error {
		var local int
		facts.onMain = unix.Gettid() == unix.Getpid()
		facts.stackPointer = uintptr(unsafe.Pointer(&local))
		stepRunning.Store(true)
		// The Go code of the step runs until the collector thread observed its collections.
		for collections.Load() < collectionsInStep {
		}
		stepRunning.Store(false)
		facts.collectionsIn = collections.Load()
		return nil
	})
	stop.Store(true)
	if collected := <-collector; collected != nil {
		t.Fatal(collected)
	}
	if err != nil {
		t.Fatal(err)
	}
	if !facts.onMain {
		t.Fatal("the step ran on a thread other than the main thread")
	}
	if facts.stackPointer >= low {
		t.Fatalf("the Go code of the step ran at %#x, not below the stack [%#x, %#x] of the main thread", facts.stackPointer, low, high)
	}
	t.Logf("the Go code of the step ran on the main thread at %#x, below its stack [%#x, %#x], during %d collections", facts.stackPointer, low, high, facts.collectionsIn)
}
