// Package adapter is the mygo framework adapter of the soksak host: it holds the run of the mygo application and implements the
// framework port of the Go language host library (docs/spec/hosts.md#mygo-host).
package adapter

import (
	"errors"
	"fmt"
	"io/fs"

	"github.com/egoist/mygo"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	adapterplatform "github.com/soksak-app/core/packages/host/mygo/src/platform"
	_ "github.com/soksak-app/core/packages/host/mygo/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/host/mygo/src/platform/linux"
	_ "github.com/soksak-app/core/packages/host/mygo/src/platform/windows"
)

// ErrNoWorkbench is the error of a start without a Workbench.
var ErrNoWorkbench = errors.New("no workbench is installed")

// Run runs the application that draws workbench, with the staged view root under frontend/ of assets. On Linux the run does not
// return once the event loop of the application started (SetMainThread): after the loop it ends the session, ends the process
// through host.ExitOnFailure when the first window failed to open, and ends it with status 0 otherwise, as the caller of Run does
// with the error of Run.
func Run(assets fs.FS, options host.Options, workbench Workbench) error {
	if workbench == nil {
		return ErrNoWorkbench
	}
	framework := NewFramework(workbench)
	session, err := host.Prepare(framework, assets, options)
	if err != nil {
		return err
	}
	defer session.End()
	framework.Serve(session.Host())
	ConfigureApplication()
	mygo.App.OnBeforeQuit(func(event *mygo.QuitEvent) {
		if !session.ShouldQuit() {
			event.PreventDefault()
		}
	})
	mygo.App.OnQuit(session.Shutdown)
	// The listener exists before the application runs, so a link that opens the application arrives too (docs/spec/native-host.md#deep-links).
	mygo.App.OnOpenURL(session.OpenDeepLink)
	mygo.App.OnDidBecomeActive(func() { host.RecordAppEvent("activated") })
	mygo.App.OnDidResignActive(func() { host.RecordAppEvent("deactivated") })
	var opening error
	mygo.App.WhenReady(func() {
		// A window opens after the application finished launching, and the steps wait for the main thread, so they run outside it.
		routine.Go("application-started", func() {
			if opening = framework.ObserveLayout(); opening == nil {
				opening = session.Open()
			}
			if opening != nil {
				mygo.App.Quit()
				return
			}
			for _, step := range session.Started() {
				step()
			}
		})
	})
	// The main goroutine runs on the main thread (the framework locks it there in its init), so the mask is the mask of the main
	// thread (docs/spec/hosts.md, main thread of the Wails host).
	if err := session.BlockAsyncSignals(); err != nil {
		return err
	}
	SetMainThread(func() {
		session.End()
		host.ExitOnFailure(openingFailure(nil, opening))
	})
	return openingFailure(mygo.App.Run(), opening)
}

// openingFailure joins err, the error of the run of the application, with opening, the error of the first window.
func openingFailure(err, opening error) error {
	if opening != nil {
		return errors.Join(err, fmt.Errorf("first window: %w", opening))
	}
	return err
}

// SetMainThread gives the application the run loop and the worker query of the main-thread protocol that the layer of the system
// registered, with exit as the work that follows the event loop (docs/spec/hosts.md#mygo-on-linux). On Linux the run of the
// application then calls the run loop of the native library on the main thread and does not return: the handlers of mygo run on
// the worker, and after the event loop exit runs on a goroutine of its own, and the process ends with status 0 when exit returns.
// It does nothing on a system whose layer registers no main thread.
func SetMainThread(exit func()) {
	if functions := adapterplatform.RegisteredMainThread(); functions.RunLoop != 0 {
		mygo.App.SetLinuxMainThread(functions.RunLoop, functions.WorkerQuery, exit)
	}
}

// ConfigureApplication sets what the host owns before the application runs. Launch Services activates an application that it
// launches unless the launch requested no activation, so the application does not activate itself
// (docs/spec/hosts.md#launch-activation). The host takes the termination signals and quits through its own save, and it sets the
// delegate of the notification center (docs/spec/hosts.md#process-lifecycle). A macOS application stays open without a window, so
// the listener of the last window keeps it running.
func ConfigureApplication() {
	mygo.App.SetName("soksak")
	mygo.App.SetSelfActivation(false)
	mygo.App.SetWindowShow(func(window uintptr) { host.ShowWindow(platform.Window(window)) })
	// On Windows each window holds its menu under the property from which the host reads the application menu, because the
	// window shows no menu bar under the page title bar (docs/spec/hosts.md#menu-titles).
	mygo.App.SetWindowMenuProperty(platform.WindowMenuProperty)
	mygo.App.SetSignalQuit(false)
	mygo.App.SetNotificationDelegate(false)
	mygo.App.OnWindowAllClosed(func() {})
}
