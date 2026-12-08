package host

import (
	"fmt"
	"os"
	"runtime"
	"runtime/debug"
	"sync"
	"testing"
	"time"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, so the tests of this package that need
// the main thread of the native library run on it as the host does (the same pattern as tests/main_test.go).
func init() { runtime.LockOSThread() }

// The tests run on goroutines of their own, and the main goroutine runs the main run loop of the process, which runs the steps
// of the main thread that runOnMainThread queues and the blocks that the native library dispatches to the main queue.
var mainThread struct {
	sync.Mutex
	steps []func()
	// loop is the main run loop of the operating system (tests/platform); signal makes it run the queued steps, and a test that
	// replaces it keeps the steps from running.
	loop   *testplatform.MainLoop
	signal func()
}

// mainThreadDeadline bounds the wait of runOnMainThread for its step, so a step that never runs fails with its call site.
var mainThreadDeadline = 30 * time.Second

// runOnMainThread runs task on the main thread and returns when it returned. It is not reentrant: a task does not call it.
func runOnMainThread(task func()) {
	_, file, line, _ := runtime.Caller(1)
	done := make(chan struct{})
	mainThread.Lock()
	mainThread.steps = append(mainThread.steps, func() {
		returned := false
		defer func() {
			// A task that does not return ends the goroutine of the main run loop (testing.T.Fatal, FailNow and SkipNow do so), and
			// then no step runs again, so each later runOnMainThread would wait forever. The process ends with the reason instead.
			if !returned {
				// A panic unwinds through this function before os.Exit ends the process, which would hide it, so its value and its
				// stack are printed first.
				if value := recover(); value != nil {
					fmt.Fprintf(os.Stderr, "a task of runOnMainThread panicked: %v\n%s\n", value, debug.Stack())
				}
				fmt.Fprintln(os.Stderr, "a task of runOnMainThread ended without returning: a testing failure must not run on the main thread")
				os.Exit(1)
			}
			close(done)
		}()
		task()
		returned = true
	})
	mainThread.Unlock()
	mainThread.signal()
	// A step that the run loop never runs ends the process with its call site, so the test that waits for it fails at once.
	select {
	case <-done:
	case <-time.After(mainThreadDeadline):
		fmt.Fprintf(os.Stderr, "runOnMainThread: the step at %s:%d did not run within %s: the main run loop does not serve it\n", file, line, mainThreadDeadline)
		os.Exit(1)
	}
}

// runMainThreadSteps runs the queued steps. The run loop calls it on the main thread.
func runMainThreadSteps() {
	mainThread.Lock()
	steps := mainThread.steps
	mainThread.steps = nil
	mainThread.Unlock()
	for _, step := range steps {
		step()
	}
}

// mainThreadFramework is the framework of a test that runs the native library: each step runs on the main thread.
type mainThreadFramework struct{ frameworkRecord }

func (mainThreadFramework) Step(task func()) { runOnMainThread(task) }

// TestMain installs the test main-thread function for both functions, because the tests of this package and the sidecars
// that they start run the darwin layer without a framework adapter and a call of a function that is not installed ends the
// process (main_thread.h). The tests run on a goroutine while the main goroutine runs the main run loop.
func TestMain(m *testing.M) {
	// The test binary started in a program child role is the program of a program run (program_child_test.go).
	if role := os.Getenv(programChildRole); role != "" {
		os.Exit(runProgramChild(role))
	}
	testplatform.InstallMainThread()
	loop, err := testplatform.StartMainLoop(runMainThreadSteps)
	if err != nil {
		panic(err)
	}
	mainThread.loop, mainThread.signal = loop, loop.Signal
	finished := make(chan int, 1)
	go func() {
		code := m.Run()
		if !removeViewStore() && code == 0 {
			code = 1
		}
		// The end of the native test interface waits until the web and network processes of WebKit that the windows of the tests
		// started have exited, so the test process leaves no process behind.
		if err := testplatform.EndNativeTest(runOnMainThread); err != nil {
			fmt.Fprintf(os.Stderr, "the native test interface did not end: %v\n", err)
			if code == 0 {
				code = 1
			}
		}
		// The stop is a step, so it ends a loop that runs, and a step that waits for the loop to run is not lost.
		runOnMainThread(mainThread.loop.Stop)
		finished <- code
	}()
	mainThread.loop.Run()
	os.Exit(<-finished)
}
