//go:build linux

package platform

import (
	"fmt"

	"github.com/ebitengine/purego"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// ActivitySources are the sources of the activity observers that the native library of Linux registers at the start of a host
// (packages/native/src/platform/linux/activity_observers.c): the focus, the unmap and the state of the windows, the focus of the
// foreign top-level windows, the screen and the keymap.
var ActivitySources = []string{
	"activity.window_focus",
	"activity.window_unmap",
	"activity.top_focus",
	"activity.window_state",
	"activity.screen",
	"activity.input_source",
}

// RunHostStart initializes GTK on the X11 backend of GDK, which the host selects, on the calling thread, which is the main thread
// of the process, runs run on a goroutine of its own and runs the main loop of the default GLib main context on the main thread
// until run returned, as the framework adapter runs the start of a host while the main thread runs its main loop. The native
// library runs each call that concerns GTK on the thread of the default main context (main_thread_linux.h), so a start that no
// main loop serves waits without an end. The display is the X server of DISPLAY, which the display run of the tests gives the
// test. It answers the code of run.
func RunHostStart(run func() int) (int, error) {
	if err := startGTK(); err != nil {
		return 0, err
	}
	var loop *MainLoop
	loop, err := StartMainLoop(func() { loop.Stop() })
	if err != nil {
		return 0, err
	}
	finished := make(chan int, 1)
	go func() {
		finished <- run()
		// The signal makes the main loop stop from a step of its own, so it ends a loop that runs.
		loop.Signal()
	}()
	loop.Run()
	return <-finished, nil
}

// startGTK selects the X11 backend of GDK through the host, as the start of the host does before its framework initializes GTK
// (docs/spec/hosts.md#x11-display), and then loads GTK and initializes it on the calling thread in place of the framework.
func startGTK() error {
	system, err := platform.Current()
	if err != nil {
		return err
	}
	if err := system.SelectDisplayBackend(); err != nil {
		return err
	}
	gtk, err := purego.Dlopen("libgtk-3.so.0", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		return fmt.Errorf("load libgtk-3.so.0: %w", err)
	}
	var initCheck func(argc, argv uintptr) int32
	purego.RegisterLibFunc(&initCheck, gtk, "gtk_init_check")
	// GTK takes no arguments.
	if initCheck(0, 0) == 0 {
		return fmt.Errorf("GTK did not open the X11 display of DISPLAY")
	}
	return nil
}

// OnHostStartThread runs task on the thread that starts a host and waits for it: the calling thread, because the start of a host on
// this system requires the main-thread functions of its framework and not a thread.
func OnHostStartThread(task func()) { task() }
