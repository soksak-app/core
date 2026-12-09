//go:build linux

package linux

// Window settings, window facts and the dialogs of the pages of a window through the window functions of the native library
// (host_api_window.h, host_api_webview.h, window_facts.h). A window is the address of its `GtkWindow`, which the framework adapter gives as the native window.

import (
	"errors"
	"fmt"
	"strings"
	"sync"
	"unsafe"

	"github.com/ebitengine/purego"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// implementation is the platform.Platform of Linux.
type implementation struct{}

func init() { platform.Register(implementation{}) }

var (
	nativeWindowPrepare          func(window uintptr)
	nativeWindowSetMainWebview   func(window uintptr) *byte
	mainSpWindowMainWebview      func(window uintptr) unsafe.Pointer
	mainSpWindowShow             func(window uintptr)
	mainSpWindowPlaceNew         func(window uintptr, failure **byte) bool
	mainSpWindowRevealAfterLoad  func(window uintptr, failure **byte) bool
	mainWindowResizeInstant      func()
	mainSpWindowFactsBegin       func(window uintptr, order *int64, failure **byte) unsafe.Pointer
	spWindowFactsFinish          func(facts unsafe.Pointer, order int64, failure **byte) *byte
	spFactsFree                  func(text *byte)
	mainSpWindowOnScreen         func(window uintptr) bool
	mainWindowTitlebarHeight     func(window uintptr) float64
	mainWindowSetTitlebarHeight  func(window uintptr, height float64, failure **byte) bool
	mainWindowControls           func(window uintptr, out *float64)
	nativeWindowConfigureMain    func(window uintptr, dark bool) bool
	nativeWindowFullscreen       func(window uintptr, on bool, callback uintptr) bool
	mainSpWindowRefreshRate      func(window uintptr) int64
	mainSpWindowContentSize      func(window uintptr, out *float64) bool
	mainSpWindowColorSpace       func(window uintptr) *byte
	mainSpWindowHit              func(window uintptr, x, y float64) *byte
	mainSpWindowMove             func(window uintptr, x, y float64) bool
	mainSpWindowRaise            func(window uintptr) bool
	mainSpWindowLower            func(window uintptr) bool
	mainSpWindowMinimize         func(window uintptr, minimized bool) bool
	mainSpScreens                func() *byte
	nativeWindowHoldDialogs      func(window, callback uintptr) unsafe.Pointer
	mainSpWindowReleaseDialogs   func(hold unsafe.Pointer)
	nativeDialogAnswer           func(request uint64, paths **byte, count uint64, cancel bool, callback uintptr)
	mainSpWindowObserveScale     func(window, changed, release, context uintptr) bool
	mainSpWindowObserveOcclusion func(window, changed, release, context uintptr) bool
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
	bind("nativeWindowFullscreen", &nativeWindowFullscreen)
	bind("main_sp_window_refresh_rate", &mainSpWindowRefreshRate)
	bind("main_sp_window_content_size", &mainSpWindowContentSize)
	bind("main_sp_window_color_space_facts", &mainSpWindowColorSpace)
	bind("main_sp_window_hit", &mainSpWindowHit)
	bind("main_sp_window_move", &mainSpWindowMove)
	bind("main_sp_window_raise", &mainSpWindowRaise)
	bind("main_sp_window_lower", &mainSpWindowLower)
	bind("main_sp_window_minimize", &mainSpWindowMinimize)
	bind("main_sp_screens", &mainSpScreens)
	bind("nativeWindowHoldDialogs", &nativeWindowHoldDialogs)
	bind("main_sp_window_release_dialogs", &mainSpWindowReleaseDialogs)
	bind("nativeDialogAnswer", &nativeDialogAnswer)
	bind("main_sp_window_observe_scale", &mainSpWindowObserveScale)
	bind("main_sp_window_observe_occlusion", &mainSpWindowObserveOcclusion)
}

// scaleCallbacks are the C functions of the scale observations, which purego makes once for the process.
var scaleCallbacks = sync.OnceValues(func() (uintptr, uintptr) {
	return purego.NewCallback(scaleChanged), purego.NewCallback(scaleReleased)
})

// scaleChanged gives a new scale factor to the receiver of the context.
func scaleChanged(context uintptr, scale int32) {
	handles.Handle(context).Value().(func(int))(int(scale))
}

// scaleReleased deletes the receiver of the context.
func scaleReleased(context uintptr) {
	handles.Handle(context).Delete()
}

// ObserveWindowScale calls changed with the new scale factor each time the scale factor of window changes
// (window_observation_linux.h), on the worker while the main thread waits. The observation ends with the window, and the library
// then releases changed. A framework adapter observes each window whose framework reports no change of its scale on Linux.
func ObserveWindowScale(window platform.Window, changed func(scale int)) error {
	changedCallback, releaseCallback := scaleCallbacks()
	handle := handles.NewHandle(changed)
	if !mainSpWindowObserveScale(uintptr(window), changedCallback, releaseCallback, uintptr(handle)) {
		handle.Delete()
		return errors.New("the scale factor of the window cannot be observed: the window is no GtkWindow")
	}
	return nil
}

// occlusionReceiver is the receiver of an occlusion observation: the change of whether the window is on screen and the end of the
// observation.
type occlusionReceiver struct {
	changed func(onScreen bool)
	ended   func()
}

// occlusionCallbacks are the C functions of the occlusion observations, which purego makes once for the process.
var occlusionCallbacks = sync.OnceValues(func() (uintptr, uintptr) {
	return purego.NewCallback(occlusionChanged), purego.NewCallback(occlusionReleased)
})

// occlusionChanged gives whether the window is on screen to the receiver of the context.
func occlusionChanged(context uintptr, onScreen bool) {
	handles.Handle(context).Value().(occlusionReceiver).changed(onScreen)
}

// occlusionReleased ends the receiver of the context and deletes it.
func occlusionReleased(context uintptr) {
	handle := handles.Handle(context)
	handle.Value().(occlusionReceiver).ended()
	handle.Delete()
}

// ObserveWindowOcclusion calls changed with whether window is on screen each time that state changes, which the library judges
// from the stacking of the X server and the state of the window (window_observation_linux.h). changed runs on the main thread,
// the thread of the default main context. The observation ends when the window is destroyed or a later observation of the window
// replaces it, and ended then runs once on that thread, after which changed runs no more. A framework adapter observes each window
// whose framework reports no change of its occlusion on Linux.
func ObserveWindowOcclusion(window platform.Window, changed func(onScreen bool), ended func()) error {
	changedCallback, releaseCallback := occlusionCallbacks()
	handle := handles.NewHandle(occlusionReceiver{changed: changed, ended: ended})
	if !mainSpWindowObserveOcclusion(uintptr(window), changedCallback, releaseCallback, uintptr(handle)) {
		handle.Delete()
		return errors.New("the occlusion of the window cannot be observed: the window is no GtkWindow, or the library cannot read the events of the root window")
	}
	return nil
}

// dialogHolds holds the handle of the request function of each hold of the dialogs that has not ended. The library delivers no
// release of the context, so the host deletes the handle after the end of the hold, which delivers no request after it returned.
var dialogHolds = struct {
	sync.Mutex
	handles map[unsafe.Pointer]handles.Handle
}{handles: map[unsafe.Pointer]handles.Handle{}}

func (implementation) HoldDialogs(window platform.Window, requested func(request uint64, json string)) (unsafe.Pointer, error) {
	handle := handles.NewHandle(requested)
	hold := nativeWindowHoldDialogs(uintptr(window), uintptr(handle))
	if hold == nil {
		handle.Delete()
		return nil, errors.New("the dialogs of the window are held already")
	}
	dialogHolds.Lock()
	dialogHolds.handles[hold] = handle
	dialogHolds.Unlock()
	return hold, nil
}

func (implementation) ReleaseDialogs(hold unsafe.Pointer) {
	mainSpWindowReleaseDialogs(hold)
	dialogHolds.Lock()
	handle, found := dialogHolds.handles[hold]
	delete(dialogHolds.handles, hold)
	dialogHolds.Unlock()
	if found {
		handle.Delete()
	}
}

// dialogRequested is the callback native_dialog_requested: it gives the number and the JSON of a request to the function of its
// hold.
func dialogRequested(context uintptr, request uint64, json *byte) {
	handles.Handle(context).Value().(func(uint64, string))(request, goString(json))
}

// AnswerDialog gives the paths to the library as texts of the C heap, which the library reads during the call; the list holds
// only those addresses.
func (implementation) AnswerDialog(request uint64, paths []string, cancel bool, answered func(failure string)) {
	// A C text ends at its first NUL, so the library would answer the dialog with the path cut there.
	for _, path := range paths {
		if strings.IndexByte(path, 0) >= 0 {
			answered("a path holds a NUL byte")
			return
		}
	}
	handle := handles.NewHandle(answered)
	texts := make([]*byte, len(paths))
	for index, path := range paths {
		texts[index] = strdup(path)
	}
	defer func() {
		for _, text := range texts {
			free(unsafe.Pointer(text))
		}
	}()
	var list **byte
	if len(texts) > 0 {
		list = &texts[0]
	}
	nativeDialogAnswer(request, list, uint64(len(texts)), cancel, uintptr(handle))
}

// dialogAnswered is the callback native_dialog_answered: it gives the end of an answer to its function, "" when the answer was
// applied.
func dialogAnswered(context uintptr, failure *byte) {
	handle := handles.Handle(context)
	answered := handle.Value().(func(string))
	handle.Delete()
	text := ""
	if failure != nil {
		text = goString(failure)
	}
	answered(text)
}

func (implementation) PrepareWindow(window platform.Window) error {
	nativeWindowPrepare(uintptr(window))
	return nil
}

// SetMainWebview registers the main web view of window. The framework adapters of the Go host give no handle of their web view, as
// on macOS, so the library finds the web view in the widget tree of the window itself.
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
		return "", fmt.Errorf("%s: the native library read no facts and wrote the reason to the application log", what)
	}
	defer spFactsFree(text)
	return goString(text), nil
}

// WindowFactsBegin reads the facts of the window but its order on the main thread; order receives the X window whose order the
// X server holds.
func (implementation) WindowFactsBegin(window platform.Window) (platform.WindowFactsRead, error) {
	var order int64
	var failure *byte
	read := mainSpWindowFactsBegin(uintptr(window), &order, &failure)
	if read == nil {
		return platform.WindowFactsRead{}, fmt.Errorf("window state: %s", ownedText(failure))
	}
	return platform.WindowFactsRead{Read: read, Order: order}, nil
}

// WindowFactsFinish adds the order of the window, which the X server answers on the calling thread, to the facts that
// WindowFactsBegin read.
func (implementation) WindowFactsFinish(read platform.WindowFactsRead) (string, error) {
	var failure *byte
	text := spWindowFactsFinish(read.Read, read.Order, &failure)
	if text == nil {
		return "", fmt.Errorf("window state: %s", ownedText(failure))
	}
	return facts(text, "window state")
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

// Fullscreen asks the window manager to put the top-level window of window into full screen or to take it out, and done receives
// the answer: the window manager reported the asked state, refused the request in its turn (a window that is not shown or is
// minimized, no window manager that supports _NET_WM_STATE_FULLSCREEN, or a later request that replaced it), the window closed,
// or the X server failed a read or the request (packages/native/src/platform/linux/window_fullscreen.h).
func (implementation) Fullscreen(window platform.Window, on bool, done func(platform.FullscreenResult, string)) error {
	handle := handles.NewHandle(done)
	if !nativeWindowFullscreen(uintptr(window), on, uintptr(handle)) {
		handle.Delete()
		return errors.New("the window does not support full screen: the handle is not a GtkWindow")
	}
	return nil
}

// fullscreenDone is the callback native_fullscreen_done: the result of a request (window_fullscreen.h, whose values are the
// platform.FullscreenResult values) and its static message, nil for a request that ended in the asked state.
func fullscreenDone(context uintptr, result int32, message *byte) {
	handle := handles.Handle(context)
	done := handle.Value().(func(platform.FullscreenResult, string))
	handle.Delete()
	text := ""
	if message != nil {
		text = goString(message)
	}
	done(platform.FullscreenResult(result), text)
}

// WindowRefreshRate returns the refresh rate (Hz) of the monitor that holds most of the window, or nil when the window is on no
// monitor or the mode of the monitor reports no rate; the library writes that reason to the application log.
func (implementation) WindowRefreshRate(window platform.Window) (*int, error) {
	if window == 0 {
		return nil, errors.New("window refresh rate: the window is gone")
	}
	rate := mainSpWindowRefreshRate(uintptr(window))
	if rate < 0 {
		return nil, fmt.Errorf("window refresh rate: the native library returned the rate %d, which is no refresh rate", rate)
	}
	if rate == 0 {
		return nil, nil
	}
	value := int(rate)
	return &value, nil
}

// WindowContentSize returns the size of the content of the window in the units of GDK.
func (implementation) WindowContentSize(window platform.Window) (width, height float64, err error) {
	var out [2]float64
	if !mainSpWindowContentSize(uintptr(window), &out[0]) {
		return 0, 0, errors.New("window content size: the window is gone or not realized, or the X server failed the read; the native library wrote the reason to the application log")
	}
	return out[0], out[1], nil
}

// WindowColorSpace returns {name, iccSHA256} of the ICC profile that a colour manager declares for the monitor of the window.
func (implementation) WindowColorSpace(window platform.Window) (string, error) {
	return facts(mainSpWindowColorSpace(uintptr(window)), "window color-space facts")
}

// WindowHit returns the hit test result {view, main, identifier, hit} at window coordinates (x, y).
func (implementation) WindowHit(window platform.Window, x, y float64) (string, error) {
	return facts(mainSpWindowHit(uintptr(window), x, y), "window hit testing")
}

// MoveWindow moves the top left of the window frame to screen coordinates (x, y).
func (implementation) MoveWindow(window platform.Window, x, y float64) error {
	if !mainSpWindowMove(uintptr(window), x, y) {
		return errors.New("window placement: the window is gone, the position is not one that X11 carries, or the X server refused the move; the native library wrote the reason to the application log")
	}
	return nil
}

// RaiseWindow asks the window manager to order the window in front of the windows of its level.
func (implementation) RaiseWindow(window platform.Window) error {
	if !mainSpWindowRaise(uintptr(window)) {
		return errors.New("the window is gone or not ordered in; the native library wrote the reason to the application log")
	}
	return nil
}

// LowerWindow asks the window manager to order the window behind the windows of its level.
func (implementation) LowerWindow(window platform.Window) error {
	if !mainSpWindowLower(uintptr(window)) {
		return errors.New("the window is gone or not ordered in; the native library wrote the reason to the application log")
	}
	return nil
}

// MinimizeWindow asks GTK to iconify the window or to deiconify it.
func (implementation) MinimizeWindow(window platform.Window, minimized bool) error {
	if !mainSpWindowMinimize(uintptr(window), minimized) {
		return errors.New("the window is gone; the native library wrote the reason to the application log")
	}
	return nil
}

// Screens returns the monitors of GDK [{x, y, width, height, scale, visible}].
func (implementation) Screens() (string, error) {
	return facts(mainSpScreens(), "display list")
}
