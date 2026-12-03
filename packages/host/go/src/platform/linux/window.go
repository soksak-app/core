//go:build linux

package linux

// Window settings and window facts through the window functions of the native library (host_api_window.h, host_api_webview.h,
// window_facts.h). A window is the address of its `GtkWindow`, which the framework adapter gives as the native window.

import (
	"errors"
	"fmt"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// implementation is the platform.Platform of Linux.
type implementation struct{}

func init() { platform.Register(implementation{}) }

var (
	nativeWindowPrepare         func(window uintptr)
	nativeWindowSetMainWebview  func(window uintptr) *byte
	mainSpWindowMainWebview     func(window uintptr) unsafe.Pointer
	mainSpWindowShow            func(window uintptr)
	mainSpWindowPlaceNew        func(window uintptr, failure **byte) bool
	mainSpWindowRevealAfterLoad func(window uintptr, failure **byte) bool
	mainWindowResizeInstant     func()
	mainSpWindowFactsBegin      func(window uintptr, order *int64) unsafe.Pointer
	spWindowFactsFinish         func(facts unsafe.Pointer, order int64) *byte
	spFactsFree                 func(text *byte)
	mainSpWindowOnScreen        func(window uintptr) bool
	mainWindowTitlebarHeight    func(window uintptr) float64
	mainWindowSetTitlebarHeight func(window uintptr, height float64, failure **byte) bool
	mainWindowControls          func(window uintptr, out *float64)
	nativeWindowConfigureMain   func(window uintptr, dark bool) bool
)

func init() {
	bind("nativeWindowPrepare", &nativeWindowPrepare)
	bind("nativeWindowSetMainWebview", &nativeWindowSetMainWebview)
	bind("main_sp_window_main_webview", &mainSpWindowMainWebview)
	bind("main_sp_window_show", &mainSpWindowShow)
	bind("main_sp_window_place_new", &mainSpWindowPlaceNew)
	bind("main_sp_window_reveal_after_load", &mainSpWindowRevealAfterLoad)
	bind("main_windowResizeInstant", &mainWindowResizeInstant)
	bind("main_sp_window_facts_begin", &mainSpWindowFactsBegin)
	bind("sp_window_facts_finish", &spWindowFactsFinish)
	bind("sp_facts_free", &spFactsFree)
	bind("main_sp_window_on_screen", &mainSpWindowOnScreen)
	bind("main_windowTitlebarHeight", &mainWindowTitlebarHeight)
	bind("main_windowSetTitlebarHeight", &mainWindowSetTitlebarHeight)
	bind("main_windowControls", &mainWindowControls)
	bind("nativeWindowConfigureMain", &nativeWindowConfigureMain)
}

func (implementation) PrepareWindow(window platform.Window) error {
	nativeWindowPrepare(uintptr(window))
	return nil
}

// SetMainWebview registers the main web view of window. The library finds the web view of the window itself.
func (implementation) SetMainWebview(window platform.Window) error {
	if failure := nativeWindowSetMainWebview(uintptr(window)); failure != nil {
		return fmt.Errorf("the main web view was not registered: %s", ownedText(failure))
	}
	return nil
}

func (implementation) MainWebview(window platform.Window) (unsafe.Pointer, error) {
	main := mainSpWindowMainWebview(uintptr(window))
	if main == nil {
		return nil, errors.New("the window has no registered app DOM webview")
	}
	return main, nil
}

func (implementation) ShowWindow(window platform.Window) error {
	// Frameworks may show a window before host preparation selects the platform.
	if err := ensureNative(); err != nil {
		return err
	}
	mainSpWindowShow(uintptr(window))
	return nil
}

func (implementation) PlaceNewWindow(window platform.Window) error {
	var failure *byte
	if !mainSpWindowPlaceNew(uintptr(window), &failure) {
		return errors.New(ownedText(failure))
	}
	return nil
}

func (implementation) RevealAfterLoad(window platform.Window) error {
	var failure *byte
	if !mainSpWindowRevealAfterLoad(uintptr(window), &failure) {
		return errors.New(ownedText(failure))
	}
	return nil
}

// InstantWindowResize makes the resize of a window take effect without an animation of the window frame.
func (implementation) InstantWindowResize() error {
	mainWindowResizeInstant()
	return nil
}

// facts moves the JSON text that packages/native returned into a Go string and releases it.
func facts(text *byte, what string) (string, error) {
	if text == nil {
		return "", fmt.Errorf("%s: the native library read no facts of the window and wrote the reason to standard error", what)
	}
	defer spFactsFree(text)
	return goString(text), nil
}

// WindowFactsBegin reads the facts of the window but its order on the main thread; order receives the X window whose order the
// X server holds.
func (implementation) WindowFactsBegin(window platform.Window) (platform.WindowFactsRead, error) {
	var order int64
	read := mainSpWindowFactsBegin(uintptr(window), &order)
	if read == nil {
		return platform.WindowFactsRead{}, errors.New("window state: the native library read no facts of the window and wrote the reason to standard error")
	}
	return platform.WindowFactsRead{Read: read, Order: order}, nil
}

// WindowFactsFinish adds the order of the window, which the X server answers on the calling thread, to the facts that
// WindowFactsBegin read.
func (implementation) WindowFactsFinish(read platform.WindowFactsRead) (string, error) {
	return facts(spWindowFactsFinish(read.Read, read.Order), "window state")
}

// WindowOnScreen reports whether some part of the window is visible on screen: mapped, viewable, neither iconified nor withdrawn,
// and not covered by the windows that the X server stacks above it (window_facts.c).
func (implementation) WindowOnScreen(window platform.Window) (bool, error) {
	if window == 0 {
		return false, errors.New("window on screen: the window is gone")
	}
	return mainSpWindowOnScreen(uintptr(window)), nil
}

// TitlebarHeight returns the title bar height (pt) in the content of the window, which is 0 on Linux: the window manager draws
// the title bar outside the content (packages/native/src/platform/linux/window_controls.h).
func (implementation) TitlebarHeight(window platform.Window) (float64, error) {
	row := mainWindowTitlebarHeight(uintptr(window))
	if row < 0 {
		return 0, errors.New("the handle is not a GtkWindow, so it has no title bar")
	}
	return row, nil
}

// SetTitlebarHeight checks the title bar height (pt) of the window, which changes nothing on Linux, and returns the failure text
// of the library for a height that is not a positive finite number.
func (implementation) SetTitlebarHeight(window platform.Window, height float64) error {
	var failure *byte
	if !mainWindowSetTitlebarHeight(uintptr(window), height, &failure) {
		return errors.New(ownedText(failure))
	}
	return nil
}

// WindowControls reads the area of the window buttons in the page, which is empty on Linux.
func (implementation) WindowControls(window platform.Window) (platform.Rect, error) {
	var out [4]float64
	mainWindowControls(uintptr(window), &out[0])
	return platform.Rect{X: out[0], Y: out[1], W: out[2], H: out[3]}, nil
}

// ConfigureMainWindow applies the light or the dark appearance to the main web view of window. GTK 3 has one theme for the windows
// of a process, the `GtkSettings` of the screen, from which WebKitGTK derives `prefers-color-scheme` of its pages, so the
// appearance applies to every window of the process (docs/spec/hosts.md#linux-state).
func (implementation) ConfigureMainWindow(window platform.Window, dark bool) error {
	if !nativeWindowConfigureMain(uintptr(window), dark) {
		return errors.New("the window has no registered main web view")
	}
	return nil
}
