package adapter

import (
	"fmt"
	"sync/atomic"

	"github.com/wailsapp/wails/v3/pkg/application"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/sok/go/src"
)

// Framework is the Wails application as the Framework port of the language host library.
type Framework struct{}

// ApplicationName is the application of endpoint.json.
func (Framework) ApplicationName() string { return "wailsv3" }

// DisplayName is the end of a window title.
func (Framework) DisplayName() string { return "Wails v3" }

// RegisteredCallbacks is 0: the framework registers no callback that it never frees.
func (Framework) RegisteredCallbacks() int64 { return 0 }

// MainPage is true: a window shows the workbench in a main page.
func (Framework) MainPage() bool { return true }

// WindowButtons is nil: the operating system layer of the host gives the title bar, whose window buttons AppKit draws on macOS
// and the layer draws on Windows (docs/spec/hosts.md#window-buttons).
func (Framework) WindowButtons() host.WindowButtons { return nil }

// running is set by Run just before the framework runs. The step of the framework reads the platform of the application, which
// only its run sets; before the run, the host runs on the main goroutine, which the framework locks to the main thread in its
// init (docs/spec/hosts.md, main thread of the Wails host).
var running atomic.Bool

// Step runs task as one step of the main thread and returns when it returned. Before the run, the caller is on the main thread,
// so the step is task itself.
func (Framework) Step(task func()) {
	if !running.Load() {
		recorded(task)()
		return
	}
	application.InvokeSync(recorded(task))
}

// Post runs task as a later step of the main thread.
func (Framework) Post(task func()) { application.InvokeAsync(recorded(task)) }

// Quit ends the application.
func (Framework) Quit() { application.Get().Quit() }

// ChooseFolder shows the folder panel attached to window.
func (Framework) ChooseFolder(window host.Frontend, title string) (string, error) {
	return application.Get().Dialog.OpenFile().CanChooseFiles(false).CanChooseDirectories(true).
		AttachToWindow(window.(Frontend).window).SetTitle(title).PromptForSingleSelection()
}

// SaveFile shows the save panel attached to window.
func (Framework) SaveFile(window host.Frontend, name, directory string) (string, error) {
	dialog := application.Get().Dialog.SaveFile().SetFilename(name)
	if directory != "" {
		dialog = dialog.SetDirectory(directory)
	}
	return dialog.AttachToWindow(window.(Frontend).window).PromptForSingleSelection()
}

// SetMenu installs the application menu.
func (Framework) SetMenu(menus []host.Menu) error {
	menu, err := applicationMenu(menus)
	if err != nil {
		return err
	}
	application.Get().Menu.Set(menu)
	return nil
}

// InstallDock installs the Dock menu of the application identifier of this build, whose new window item has the title
// newWindowTitle, and which receives the deep links on Linux.
func (f Framework) InstallDock(newWindowTitle string, newWindow func(), openLink func(string)) error {
	system, err := platform.Current()
	if err != nil {
		return err
	}
	identifier, err := sok.IdentityOf(f.ApplicationName())
	if err != nil {
		return err
	}
	return system.InstallDock(identifier, newWindowTitle, newWindow, openLink)
}

// NewWindow creates a window whose content reaches under a hidden title bar.
func (Framework) NewWindow(options host.WindowOptions) host.Frontend {
	// The host validated the stored background as #rrggbb before it passes the window options, so a value that fails here is a defect
	// of the host and stops the window with its value.
	background, err := WindowBackground(options)
	if err != nil {
		panic(fmt.Sprintf("window %s: %v", options.Name, err))
	}
	return Frontend{window: application.Get().Window.NewWithOptions(application.WebviewWindowOptions{
		Name: options.Name, Title: options.Title, Width: WailsPixels(options.Width), Height: WailsPixels(options.Height),
		Mac: application.MacWindow{TitleBar: application.MacTitleBarHidden},
		// The window is shown after the first screen is displayed (docs/spec/native-host.md#page-start). When the preparation ends, reveal shows it.
		URL: options.URL, DevToolsEnabled: true, BackgroundColour: background, Hidden: true,
	})}
}

// Windows returns the windows that are open.
func (Framework) Windows() []host.Frontend {
	windows := application.Get().Window.GetAll()
	frontends := make([]host.Frontend, 0, len(windows))
	for _, window := range windows {
		webview, ok := window.(*application.WebviewWindow)
		if !ok {
			panic(fmt.Sprintf("the window %s is not a web view window", window.Name()))
		}
		frontends = append(frontends, Frontend{window: webview})
	}
	return frontends
}
