package adapter

import (
	"math"
	"unsafe"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// Frontend is a Wails window as the Frontend port of the language host library. Two values of one window are equal.
type Frontend struct {
	window *application.WebviewWindow
}

func (f Frontend) ID() uint              { return f.window.ID() }
func (f Frontend) Name() string          { return f.window.Name() }
func (f Frontend) SetTitle(title string) { f.window.SetTitle(title) }

// SetBackground sets the window background to the #rrggbb colour. A value that is not #rrggbb is refused before the window changes.
func (f Frontend) SetBackground(color string) error {
	rgba, err := backgroundRGBA(color)
	if err != nil {
		return err
	}
	f.window.SetBackgroundColour(rgba)
	return nil
}

func (f Frontend) Show()              { f.window.Show() }
func (f Frontend) Focus()             { f.window.Focus() }
func (f Frontend) IsFocused() bool    { return f.window.IsFocused() }
func (f Frontend) Close()             { f.window.Close() }
func (f Frontend) Maximize()          { f.window.Maximise() }
func (f Frontend) Unmaximize()        { f.window.UnMaximise() }
func (f Frontend) IsMaximized() bool  { return f.window.IsMaximised() }
func (f Frontend) IsFullscreen() bool { return f.window.IsFullscreen() }
func (f Frontend) IsMinimized() bool  { return f.window.IsMinimised() }

// NativeWindow is the native window, or the zero Window once the framework closed the window. Wails gives the handle as a pointer
// on macOS and as an integer on Windows, and either converts to the integer of the handle.
func (f Frontend) NativeWindow() platform.Window {
	return platform.Window(uintptr(f.window.NativeWindow()))
}

// WailsPixels is the nearest integer of a logical length of the port, which Wails holds as an integer.
func WailsPixels(length float64) int { return int(math.Round(length)) }

// SetSize sets the size in logical pixels.
func (f Frontend) SetSize(width, height float64) {
	f.window.SetSize(WailsPixels(width), WailsPixels(height))
}

// SetPosition sets the position in logical pixels.
func (f Frontend) SetPosition(x, y float64) { f.window.SetPosition(WailsPixels(x), WailsPixels(y)) }

// Size is the size in logical pixels.
func (f Frontend) Size() (width, height float64) {
	w, h := f.window.Size()
	return float64(w), float64(h)
}

// Position is the position in logical pixels.
func (f Frontend) Position() (x, y float64) {
	left, top := f.window.Position()
	return float64(left), float64(top)
}

// Emit delivers an event to the page of the window.
func (f Frontend) Emit(name string, data ...any) { f.window.EmitEvent(name, data...) }

// WailsWindowEvent is the Wails event of a window event of the port. Of the systems of the adapter, Wails reports the end of the
// page process, a change of the backing scale and a change of the occlusion only on macOS, and the commit of the page with an event
// of each system, so the layer of the system watches that end and those changes and names the event of that commit
// (OnWindowEvent).
func WailsWindowEvent(event host.WindowEvent) events.WindowEventType {
	return map[host.WindowEvent]events.WindowEventType{
		host.WindowResize:    events.Common.WindowDidResize,
		host.WindowMove:      events.Common.WindowDidMove,
		host.WindowFocus:     events.Common.WindowFocus,
		host.WindowFocusLost: events.Common.WindowLostFocus,
	}[event]
}

// OnWindowEvent runs listener for each occurrence of event. The layer of the system watches the end of the page process, the
// change of the backing scale and the change of the occlusion and names the event of the commit of the page.
func (f Frontend) OnWindowEvent(event host.WindowEvent, listener func()) {
	place := "web view process"
	switch event {
	case host.WindowWorkbenchEnded, host.WindowWorkbenchCommitted:
	case host.WindowScaleChanged:
		place = "window scale"
	case host.WindowShow, host.WindowHide:
		place = "window occlusion"
	default:
		f.window.OnWindowEvent(WailsWindowEvent(event), func(*application.WindowEvent) { listener() })
		return
	}
	layer, err := adapterplatform.Current()
	if err != nil {
		host.LogError(place, f.window.Name()+": "+err.Error())
		return
	}
	switch event {
	case host.WindowWorkbenchEnded:
		layer.WatchPageProcessEnd(f.window, listener)
	case host.WindowScaleChanged:
		layer.WatchScaleChange(f.window, listener)
	case host.WindowShow, host.WindowHide:
		layer.WatchOcclusion(f.window, event == host.WindowShow, listener)
	default:
		f.window.OnWindowEvent(layer.PageCommitEvent(), func(*application.WindowEvent) { listener() })
	}
}

// OnClosing runs hook when the window is asked to close. A hook that returns true cancels the close.
func (f Frontend) OnClosing(hook func() (keep bool)) {
	f.window.RegisterHook(events.Common.WindowClosing, func(event *application.WindowEvent) {
		if hook() {
			event.Cancel()
		}
	})
}

// AfterPresentation is the presentation notice of the main page.
func (f Frontend) AfterPresentation(done func(err error)) error {
	system, err := platform.Current()
	if err != nil {
		return err
	}
	return system.AfterPresentation(f.NativeWindow(), func() { done(nil) })
}

// AfterDrawn is the drawing notice of the main page: the rendering update of the page that shows the drawing of ticket presented.
func (f Frontend) AfterDrawn(ticket uint64, done func(err error)) error {
	system, err := platform.Current()
	if err != nil {
		return err
	}
	return system.AfterDrawn(f.NativeWindow(), ticket, done)
}

// AfterInput is the input notice of the main page: the receipt of the platform answered the delivery after the page received the
// input, so done runs at once.
func (f Frontend) AfterInput(done func(err error)) error {
	done(nil)
	return nil
}

// SettledPresentation is the settled presentation of the main page: the block of its main web view.
func (f Frontend) SettledPresentation() (unsafe.Pointer, error) {
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	return system.MainPresentation(f.NativeWindow())
}

// StartWorkbench reloads the main page.
func (f Frontend) StartWorkbench() { f.window.Reload() }

// CallWorkbench runs script in the main page.
func (f Frontend) CallWorkbench(script string) { f.window.ExecJS(script) }

// Frames is nil: WebKit draws the workbench of this host.
func (f Frontend) Frames() *host.WindowFrames { return nil }
