package platform

import (
	"fmt"

	sys "golang.org/x/sys/windows"
)

// ActivitySources are the sources of the activity observers that the platform code of Windows registers at the start of a host
// (packages/host/go/src/platform/windows/activity_observers.go): the foreground window, the minimize of the windows of the process,
// the screen and the input source.
var ActivitySources = []string{
	"activity.window_focus",
	"activity.window_state",
	"activity.screen",
	"activity.input_source",
}

// hostStart is the message loop of RunHostStart and the tasks that OnHostStartThread hands it.
var hostStart struct {
	loop  *MainLoop
	tasks chan func()
}

// RunHostStart initializes COM on the main thread in a single-threaded apartment, as the framework does on its UI thread before
// the start of a host, and runs run on a goroutine of its own and the message loop of the main thread until run returned, as the
// framework adapter runs the message loop of its UI thread after the start of a host. The platform code of Windows queues the work of its UI
// thread to the message window that InstallMainThread created on the main thread, so a start that no message loop serves waits
// without an end. It answers the code of run.
func RunHostStart(run func() int) (int, error) {
	// The TSF observer of the input source creates a COM object on the UI thread, which needs the apartment of the framework.
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil {
		return 0, fmt.Errorf("COM on the main thread: %w", err)
	}
	hostStart.tasks = make(chan func(), 1)
	loop, err := StartMainLoop(func() {
		select {
		case task := <-hostStart.tasks:
			task()
		default:
			hostStart.loop.Stop()
		}
	})
	if err != nil {
		return 0, err
	}
	hostStart.loop = loop
	finished := make(chan int, 1)
	go func() {
		finished <- run()
		// The signal makes the message loop stop from a message of its own, so it ends a loop that runs.
		loop.Signal()
	}()
	loop.Run()
	return <-finished, nil
}

// OnHostStartThread runs task on the thread that starts a host and waits for it. The Windows host starts on the main thread, whose
// message loop the framework then runs (docs/spec/host-contract.md, host.main-thread.start-on-the-framework-thread), so a run of
// RunHostStart hands the task to its message loop.
func OnHostStartThread(task func()) {
	done := make(chan struct{})
	hostStart.tasks <- func() { defer close(done); task() }
	hostStart.loop.Signal()
	<-done
}
