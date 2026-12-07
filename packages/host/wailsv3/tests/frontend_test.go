package adapter_test

// Checks the Frontend port of the Wails framework adapter on a Wails window (frontend.go). The application does not run, so the
// window has no native window, and the events reach the window as Wails delivers them, through HandleWindowEvent.

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/wailsv3/src"
)

// frontendWindow opens a Wails window named name through the framework of the adapter and returns its Frontend and its Wails window.
func frontendWindow(t *testing.T, name string) (adapter.Frontend, *application.WebviewWindow) {
	t.Helper()
	application.New(application.Options{Name: "soksak-frontend-test"})
	frontend := (adapter.Framework{}).NewWindow(host.WindowOptions{Name: name, Title: name, Width: 400, Height: 300}).(adapter.Frontend)
	window, ok := application.Get().Window.GetByName(name)
	if !ok {
		t.Fatalf("the window %s is not a window of the application", name)
	}
	return frontend, window.(*application.WebviewWindow)
}

// A window that Wails has not created yet is the window of its options and holds no native window, and it reads as neither focused
// nor maximized, full screen or minimized.
// contract: wailsv3.frontend.reads-the-wails-window
func TestTheFrontendOfAWindowBeforeTheRunHoldsNoNativeWindow(t *testing.T) {
	frontend, window := frontendWindow(t, "frontend-before-run")
	if frontend.Name() != "frontend-before-run" || frontend.ID() != window.ID() {
		t.Fatalf("the frontend is %s %d, want the window %s %d", frontend.Name(), frontend.ID(), window.Name(), window.ID())
	}
	if frontend.NativeWindow() != 0 {
		t.Fatalf("the window before the run holds the native window %#x", frontend.NativeWindow())
	}
	if frontend.IsFocused() || frontend.IsMaximized() || frontend.IsFullscreen() || frontend.IsMinimized() {
		t.Fatal("the window before the run reads as focused, maximized, full screen or minimized")
	}
	if frontend.Frames() != nil {
		t.Fatal("the frontend counts frames, which WebKit draws in this host")
	}
}

// A closing hook that keeps the window cancels the close: the hook runs once and the window stays a window of the application.
// contract: wailsv3.frontend.closing-hook-keeps-the-window
func TestAClosingHookThatKeepsTheWindowCancelsTheClose(t *testing.T) {
	frontend, window := frontendWindow(t, "frontend-kept")
	asked := 0
	frontend.OnClosing(func() bool {
		asked++
		return true
	})
	window.HandleWindowEvent(uint(events.Common.WindowClosing))
	if asked != 1 {
		t.Fatalf("the closing hook ran %d times, want once", asked)
	}
	if _, ok := application.Get().Window.GetByName("frontend-kept"); !ok {
		t.Fatal("the kept window is no longer a window of the application")
	}
}

// A window event of the port reaches its listener when Wails delivers the Wails event of that window event.
// contract: wailsv3.frontend.window-events-reach-their-listeners
func TestAWindowEventReachesItsListenerThroughTheWailsEvent(t *testing.T) {
	frontend, window := frontendWindow(t, "frontend-events")
	resized, moved := make(chan struct{}, 1), make(chan struct{}, 1)
	frontend.OnWindowEvent(host.WindowResize, func() { resized <- struct{}{} })
	frontend.OnWindowEvent(host.WindowMove, func() { moved <- struct{}{} })
	window.HandleWindowEvent(uint(events.Common.WindowDidResize))
	<-resized
	window.HandleWindowEvent(uint(events.Common.WindowDidMove))
	<-moved
}

// The receipt of the platform answered the delivery of an input after the page received it, so the input notice answers at once.
// contract: wailsv3.frontend.input-notice-answers-at-once
func TestTheInputNoticeOfTheMainPageAnswersAtOnce(t *testing.T) {
	answered := 0
	if err := (adapter.Frontend{}).AfterInput(func(err error) {
		if err != nil {
			t.Errorf("the input notice answered %v", err)
		}
		answered++
	}); err != nil {
		t.Fatal(err)
	}
	if answered != 1 {
		t.Fatalf("the input notice answered %d times before it returned, want once", answered)
	}
}
