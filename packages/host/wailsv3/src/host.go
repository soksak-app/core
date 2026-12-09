// Package adapter is the Wails framework adapter of the soksak host: it holds the run of the Wails application and implements the
// framework port of the Go language host library (docs/spec/hosts.md#mygo-host).
package adapter

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"log/slog"
	"sync/atomic"
	"unsafe"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/linux"
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/windows"
)

// FrameworkLogLevel is the level of the logger of the Wails framework. The asset server of the framework writes the line
// `[AssetFileServerFS] Handling request` at the level info for every file that a page requests, which filled the standard error
// with 2.0 MB of lines that carry no failure and hid the crash output of the runtime. The events `host.binding.call` and the
// page records state the requests that matter; the framework keeps its warnings and errors.
const FrameworkLogLevel = slog.LevelWarn

// runningHost is the host of the application that Run runs, or nil while no application runs.
var runningHost atomic.Pointer[host.Host]

// RunPageCommand runs the declared command name with params on the main page of the window named window, and returns the reply of the
// page. The request is the external command request of the host, so the page runs the command through its command runtime. It fails
// when no application runs.
func RunPageCommand(ctx context.Context, window, name string, params json.RawMessage) (json.RawMessage, error) {
	h := runningHost.Load()
	if h == nil {
		return nil, errors.New("run command " + name + ": no application runs")
	}
	return host.PageCommand(ctx, h, window, name, params)
}

// Run runs the application that uses frontend/ in assets as its asset root.
func Run(assets fs.FS, options host.Options) error {
	session, err := host.Prepare(Framework{}, assets, options)
	if err != nil {
		return err
	}
	defer session.End()
	runningHost.Store(session.Host())
	defer runningHost.Store(nil)
	bindings, err := NewBindings(session.Host())
	if err != nil {
		return err
	}
	app := application.New(application.Options{
		Name: "soksak", Description: "soksak layout running in Wails v3",
		Assets: application.AssetOptions{
			Handler:    application.BundledAssetFileServer(assets),
			Middleware: application.Middleware(session.Assets("x-wails-window-id", "/wails/custom.js")),
		},
		Services:   []application.Service{application.NewService(bindings)},
		LogLevel:   FrameworkLogLevel,
		ShouldQuit: session.ShouldQuit,
		Mac:        LaunchMacOptions(),
		Linux:      LaunchLinuxOptions(),
		Windows:    LaunchWindowsOptions(),
		// The default signal handler of Wails does not receive SIGHUP and only holds the signals after the first one, so
		// it does not end the process with the default action. The handler that Prepare registered
		// keeps the termination signal contract of the host specification (docs/spec/hosts.md).
		DisableDefaultSignalHandler: true,
		// Wails errors are written as error lines of the host instead of the level prefix of the default logger. The window check reads those lines as errors
		// (docs/spec/hosts.md#application-log).
		ErrorHandler: func(err error) { host.LogError("wails", err) },
		OnShutdown:   session.Shutdown,
	})
	app.Event.OnApplicationEvent(events.Mac.ApplicationDidBecomeActive, func(*application.ApplicationEvent) {
		host.RecordAppEvent("activated")
	})
	app.Event.OnApplicationEvent(events.Mac.ApplicationDidResignActive, func(*application.ApplicationEvent) {
		host.RecordAppEvent("deactivated")
	})
	// A deep link that opens the application arrives as the framework event of the URL (docs/spec/native-host.md#deep-links).
	// The host delivers the deep link of the start argument itself, and Wails emits the same address on Windows from the arguments
	// of the process, so that address is delivered once.
	app.Event.OnApplicationEvent(events.Common.ApplicationLaunchedWithUrl, func(event *application.ApplicationEvent) {
		if url := event.Context().URL(); url != options.DeepLink {
			session.OpenDeepLink(url)
		}
	})
	if err := session.Open(); err != nil {
		return err
	}
	for _, step := range session.Started() {
		app.Event.OnApplicationEvent(events.Common.ApplicationStarted, func(*application.ApplicationEvent) { step() })
	}
	// The main goroutine runs on the main thread (the framework locks it there in its init), so the mask is the mask of the main
	// thread (docs/spec/hosts.md, main thread of the Wails host).
	if err := session.BlockAsyncSignals(); err != nil {
		return err
	}
	running.Store(true)
	return app.Run()
}

// LaunchMacOptions returns the macOS options of the application. Launch Services activates an application that it launches
// unless the launch requested no activation (`open -g`, kLSLaunchDontSwitch, NSWorkspaceOpenConfiguration.activates false),
// so the application does not activate itself when it finishes launching, which Wails does by default and which brings a
// background launch to the front, and a window shows through the show of the host, because Wails orders every window that it
// shows front (docs/spec/hosts.md#launch-activation).
//
// The run loop and the worker query are the ones that the layer of darwin registered when it started the main-thread protocol of the
// native library (docs/spec/hosts.md#main-thread-of-the-wails-host).
func LaunchMacOptions() application.MacOptions {
	mainThread := adapterplatform.MacOptions()
	return application.MacOptions{
		ActivationPolicy: application.ActivationPolicyRegular, DisableActivationOnLaunch: true,
		WindowShow: func(window unsafe.Pointer) { host.ShowWindow(platform.Window(uintptr(window))) },
		RunLoop:    mainThread.RunLoop, WorkerQuery: mainThread.WorkerQuery,
	}
}

// LaunchLinuxOptions returns the Linux options of the application: the run loop and the worker query that the layer of Linux
// registered when it started the main-thread protocol of the native library, so the main loop of GTK runs inside that run loop and
// the main-thread work of Wails runs on the worker of the protocol (docs/spec/hosts.md#main-thread-of-the-wails-host). On another
// system they are the zero options.
func LaunchLinuxOptions() application.LinuxOptions {
	return adapterplatform.LinuxOptions()
}

// LaunchWindowsOptions returns the Windows options of the application. Wails shows a window with SW_SHOW, which activates it, so a
// window shows through the show of the host, which keeps the front (docs/spec/hosts.md#launch-activation). The platform takes the
// WebView2 of each window, on which its input, its capture and the end of its page act, from its set up to its close.
func LaunchWindowsOptions() application.WindowsOptions {
	return application.WindowsOptions{
		WindowShow:    func(window uintptr) { host.ShowWindow(platform.Window(window)) },
		WebviewReady:  setWebview,
		WebviewClosed: endWebview,
	}
}

// setWebview gives the platform the WebView2 of window, with the end of its page, which endPage delivers.
func setWebview(window uintptr, core, controller unsafe.Pointer) {
	holder, err := webviewHolder()
	if err == nil {
		err = holder.SetWebview(platform.Window(window), core, controller, func() { endPage(window) })
	}
	if err != nil {
		host.LogError("window web view", err)
	}
}

// endWebview releases the WebView2 of window that setWebview gave.
func endWebview(window uintptr) {
	holder, err := webviewHolder()
	if err != nil {
		host.LogError("window web view", err)
		return
	}
	holder.EndWebview(platform.Window(window))
}

func webviewHolder() (platform.WebviewHolder, error) {
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	holder, ok := system.(platform.WebviewHolder)
	if !ok {
		return nil, errors.New("the platform takes no web view of a window")
	}
	return holder, nil
}

// endPage delivers the end of the page of the window whose handle is window to the layer of the system, whose listeners are those of
// the window event WindowWorkbenchEnded (Frontend.OnWindowEvent): Wails reports no end of a page on Windows, so the end that the
// platform reads is the source of that event there.
func endPage(window uintptr) {
	layer, err := adapterplatform.Current()
	if err != nil {
		host.LogError("web view process", err)
		return
	}
	ender, ok := layer.(adapterplatform.PageEnder)
	if !ok {
		host.LogError("web view process", fmt.Errorf("the page of the window %#x ended, and the layer of the system takes no end of a page", window))
		return
	}
	for _, each := range application.Get().Window.GetAll() {
		if webview, ok := each.(*application.WebviewWindow); ok && uintptr(webview.NativeWindow()) == window {
			ender.EndPage(webview)
			return
		}
	}
	host.LogError("window web view", fmt.Errorf("the page of the window %#x ended, and no open window has that handle", window))
}
