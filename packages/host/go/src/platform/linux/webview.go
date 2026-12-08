//go:build linux

package linux

// The file drop of the main web view, the keyboard of the workbench, the surface hosts in the window composition of the main
// web view and the native web views of the host, the modal web views (host_api_webview.h), and the observation of the end of the
// web process of a web view (webview_process_end.h).

import (
	"errors"
	"sync"
	"unsafe"

	"github.com/ebitengine/purego"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
)

var (
	windowFileDrop             func(main unsafe.Pointer, context uintptr) bool
	mainSpWindowFocusWorkbench func(window uintptr)
	mainSpWindowKeysDecided    func(window uintptr)
	mainSpWindowKeysPageEnded  func(window uintptr)
	mainSpWindowModalHold      func(window uintptr)
	mainSpWindowModalHoldEnd   func(window uintptr)

	mainSpWindowNativeView         func(window uintptr) unsafe.Pointer
	mainViewRetain                 func(view unsafe.Pointer)
	mainViewRelease                func(view unsafe.Pointer)
	mainSpSurfaceCreate            func(window uintptr) unsafe.Pointer
	mainSpSurfaceClose             func(surface unsafe.Pointer)
	mainSpSurfaceSetLayer          func(surface unsafe.Pointer, layer int32)
	mainSpSurfaceRaise             func(surface unsafe.Pointer)
	mainSpSurfaceSetClip           func(surface unsafe.Pointer, clipped bool, x, y, width, height float64)
	mainSpSurfaceFocus             func(surface unsafe.Pointer)
	mainSpSurfaceFocusForRegion    func(surface unsafe.Pointer)
	mainSpSurfaceSetWindowOverlays func(window uintptr, rects *float64, count uint64)
	mainWebviewSetFrame            func(view unsafe.Pointer, x, y, width, height float64)
	mainWebviewGetFrame            func(view unsafe.Pointer, out *float64)
	mainWebviewSetSurfaceHidden    func(view unsafe.Pointer, hidden bool)
	mainWebviewSetSurfaceAlpha     func(view unsafe.Pointer, alpha float64)
	mainWebviewSetSurfaceOverlays  func(view unsafe.Pointer, values *float64, count uint64)
	modalAligned                   func(window uintptr, x, y, width, height float64, out *float64)
	mainSpWebviewCollectGarbage    func(view unsafe.Pointer) bool
	mainSpWebviewObserveProcessEnd func(view, ended, release, context uintptr) bool

	nativeWebviewCreate     func(window uintptr, identifier uint64, name, script string, x, y, width, height float64, hidden, transparent bool) unsafe.Pointer
	nativeWebviewNavigate   func(view unsafe.Pointer, url string) bool
	nativeWebviewBounds     func(view unsafe.Pointer, x, y, width, height float64)
	nativeWebviewHidden     func(view unsafe.Pointer, hidden bool)
	nativeWebviewBackground func(view unsafe.Pointer, enabled bool)
	nativeWebviewEval       func(view unsafe.Pointer, script string)
	nativeWebviewClose      func(view unsafe.Pointer)
	modalViewConfigure      func(view unsafe.Pointer, title string, radius float64)
	modalViewFocus          func(view unsafe.Pointer, take int32)
)

func init() {
	bind("windowFileDrop", &windowFileDrop)
	bind("modalAligned", &modalAligned)
	bind("main_sp_window_focus_workbench", &mainSpWindowFocusWorkbench)
	bind("main_sp_window_keys_decided", &mainSpWindowKeysDecided)
	bind("main_sp_window_keys_page_ended", &mainSpWindowKeysPageEnded)
	bind("main_sp_window_modal_hold", &mainSpWindowModalHold)
	bind("main_sp_window_modal_hold_end", &mainSpWindowModalHoldEnd)
	bind("main_sp_window_native_view", &mainSpWindowNativeView)
	bind("main_view_retain", &mainViewRetain)
	bind("main_view_release", &mainViewRelease)
	bind("main_sp_surface_create", &mainSpSurfaceCreate)
	bind("main_sp_surface_close", &mainSpSurfaceClose)
	bind("main_sp_surface_set_layer", &mainSpSurfaceSetLayer)
	bind("main_sp_surface_raise", &mainSpSurfaceRaise)
	bind("main_sp_surface_set_clip", &mainSpSurfaceSetClip)
	bind("main_sp_surface_focus", &mainSpSurfaceFocus)
	bind("main_sp_surface_focus_for_region", &mainSpSurfaceFocusForRegion)
	bind("main_sp_surface_set_window_overlays", &mainSpSurfaceSetWindowOverlays)
	bind("main_webviewSetFrame", &mainWebviewSetFrame)
	bind("main_webviewGetFrame", &mainWebviewGetFrame)
	bind("main_webviewSetSurfaceHidden", &mainWebviewSetSurfaceHidden)
	bind("main_webviewSetSurfaceAlpha", &mainWebviewSetSurfaceAlpha)
	bind("main_webviewSetSurfaceOverlays", &mainWebviewSetSurfaceOverlays)
	bind("main_sp_webview_collect_garbage", &mainSpWebviewCollectGarbage)
	bind("main_sp_webview_observe_process_end", &mainSpWebviewObserveProcessEnd)
	bind("nativeWebviewCreate", &nativeWebviewCreate)
	bind("nativeWebviewNavigate", &nativeWebviewNavigate)
	bind("nativeWebviewBounds", &nativeWebviewBounds)
	bind("nativeWebviewHidden", &nativeWebviewHidden)
	bind("nativeWebviewBackground", &nativeWebviewBackground)
	bind("nativeWebviewEval", &nativeWebviewEval)
	bind("nativeWebviewClose", &nativeWebviewClose)
	bind("modalViewConfigure", &modalViewConfigure)
	bind("modalViewFocus", &modalViewFocus)
}

// FileDrop gives the JSON of the files dropped on the main web view to dropped; the library delivers them through the host callback
// file_dropped and releases dropped through file_drop_released.
func (implementation) FileDrop(main unsafe.Pointer, dropped func(json string)) error {
	handle := handles.NewHandle(dropped)
	if !windowFileDrop(main, uintptr(handle)) {
		handle.Delete()
		return errors.New("the main web view has no window for file drops")
	}
	return nil
}

// fileDropped is the callback file_dropped: it gives the JSON of the dropped files to the receiver of the context.
func fileDropped(context uintptr, json *byte) {
	handles.Handle(context).Value().(func(string))(goString(json))
}

// fileDropReleased is the callback file_drop_released: it deletes the receiver of the context.
func fileDropReleased(context uintptr) {
	handles.Handle(context).Delete()
}

// FocusWorkbench gives the keyboard of window to the workbench, or records the move while a modal holds the keyboard.
func (implementation) FocusWorkbench(window platform.Window) {
	mainSpWindowFocusWorkbench(uintptr(window))
}

// KeysDecided gives the keys of window that waited for the decision of its workbench.
func (implementation) KeysDecided(window platform.Window) {
	mainSpWindowKeysDecided(uintptr(window))
}

// KeysPageEnded gives the keys of window that waited for the decision of its workbench, which ended with its page.
func (implementation) KeysPageEnded(window platform.Window) {
	mainSpWindowKeysPageEnded(uintptr(window))
}

// ModalHold lets the keys of window wait for its modal.
func (implementation) ModalHold(window platform.Window) {
	mainSpWindowModalHold(uintptr(window))
}

// ModalHoldEnd ends the wait of the keys of window for its modal.
func (implementation) ModalHoldEnd(window platform.Window) {
	mainSpWindowModalHoldEnd(uintptr(window))
}

// NativeView returns the registered main web view of window, or the native view in it when no main web view is registered.
func (implementation) NativeView(window platform.Window) unsafe.Pointer {
	return mainSpWindowNativeView(uintptr(window))
}

// RetainView keeps view alive until ReleaseView.
func (implementation) RetainView(view unsafe.Pointer) { mainViewRetain(view) }

// ReleaseView ends a RetainView of view.
func (implementation) ReleaseView(view unsafe.Pointer) { mainViewRelease(view) }

// CreateSurface adds a surface host to the window composition of the main web view of window. The library writes the reason of
// a refusal to the application log.
func (implementation) CreateSurface(window platform.Window) (unsafe.Pointer, error) {
	surface := mainSpSurfaceCreate(uintptr(window))
	if surface == nil {
		return nil, errors.New("the window has no registered main web view and no native view in it")
	}
	return surface, nil
}

// SetSurfaceLayer gives surface the layer of the seat of its surface, which orders it among the hosts of its container.
func (implementation) SetSurfaceLayer(surface unsafe.Pointer, layer int) error {
	mainSpSurfaceSetLayer(surface, int32(layer))
	return nil
}

// RaiseSurface puts surface at the top of its layer.
func (implementation) RaiseSurface(surface unsafe.Pointer) error {
	mainSpSurfaceRaise(surface)
	return nil
}

// CloseSurface removes surface from its window composition.
func (implementation) CloseSurface(surface unsafe.Pointer) { mainSpSurfaceClose(surface) }

// SetSurfaceBounds places surface at the frame in the coordinates of the page of the main web view.
func (implementation) SetSurfaceBounds(surface unsafe.Pointer, x, y, width, height float64) {
	mainWebviewSetFrame(surface, x, y, width, height)
}

// SurfaceFrame returns the current frame of surface. The library fits the declared frame to pixels, so it can differ from the
// frame that the page sent, and the page receives that difference.
func (implementation) SurfaceFrame(surface unsafe.Pointer) platform.Rect {
	var out [4]float64
	mainWebviewGetFrame(surface, &out[0])
	return platform.Rect{X: out[0], Y: out[1], W: out[2], H: out[3]}
}

// SetSurfaceClip limits the drawing of surface to the rectangle, or removes the limit when clipped is false.
func (implementation) SetSurfaceClip(surface unsafe.Pointer, clipped bool, x, y, width, height float64) {
	mainSpSurfaceSetClip(surface, clipped, x, y, width, height)
}

// SetSurfaceHiddenHandle hides or shows surface.
func (implementation) SetSurfaceHiddenHandle(surface unsafe.Pointer, hidden bool) {
	mainWebviewSetSurfaceHidden(surface, hidden)
}

// FocusSurface gives the keyboard of the window to surface, or records the move while a modal holds the keyboard.
func (implementation) FocusSurface(surface unsafe.Pointer) { mainSpSurfaceFocus(surface) }

// FocusSurfaceForRegion lets surface hold the keyboard and keep its keys until its region exists.
func (implementation) FocusSurfaceForRegion(surface unsafe.Pointer) {
	mainSpSurfaceFocusForRegion(surface)
}

// SetSurfaceAlphaHandle sets the opacity of surface.
func (implementation) SetSurfaceAlphaHandle(surface unsafe.Pointer, alpha float64) {
	mainWebviewSetSurfaceAlpha(surface, alpha)
}

// SetWindowOverlays gives the visible overlays of window to the library, which leaves their rectangles out of the surface hosts of
// the composition of the window.
func (implementation) SetWindowOverlays(window platform.Window, overlays []platform.WindowOverlay) error {
	if window == 0 {
		return errors.New("cannot set window overlays without a window")
	}
	values := platform.VisibleWindowOverlayRects(overlays)
	var data *float64
	if len(values) > 0 {
		data = &values[0]
	}
	mainSpSurfaceSetWindowOverlays(uintptr(window), data, uint64(len(values)/5))
	return nil
}

// surfaceOverlayValues returns the values of the native overlay call: five per overlay, the left, top, right and bottom insets
// and then 1 when visible or 0 when not.
func surfaceOverlayValues(overlays []platform.DOMOverlay) []float64 {
	values := make([]float64, 0, len(overlays)*5)
	for _, overlay := range overlays {
		visible := 0.0
		if overlay.Visible {
			visible = 1
		}
		values = append(values, overlay.Left, overlay.Top, overlay.Right, overlay.Bottom, visible)
	}
	return values
}

// SetSurfaceOverlays gives the overlays of the page over surface to the library.
func (implementation) SetSurfaceOverlays(surface unsafe.Pointer, overlays []platform.DOMOverlay) error {
	values := surfaceOverlayValues(overlays)
	var data *float64
	if len(values) > 0 {
		data = &values[0]
	}
	mainWebviewSetSurfaceOverlays(surface, data, uint64(len(overlays)))
	return nil
}

// AlignRect fits the region inward to the device pixels of the window: the library writes the rectangle and then the scale
// factor of the window, and writes the scale 0 for a handle that names no window, which the caller refuses.
func (implementation) AlignRect(window platform.Window, at platform.Rect) (platform.Rect, float64, error) {
	var out [5]float64
	modalAligned(uintptr(window), at.X, at.Y, at.W, at.H, &out[0])
	return platform.Rect{X: out[0], Y: out[1], W: out[2], H: out[3]}, out[4], nil
}

// CollectGarbage sends the JavaScript garbage collection request to the web process of view, which runs a full collection before
// it handles a later message of view. The library writes the reason of a refusal, and a failure of the request in the web process,
// to the application log.
func (implementation) CollectGarbage(view unsafe.Pointer) error {
	if !mainSpWebviewCollectGarbage(view) {
		return errors.New("the JavaScript garbage collection request is refused: the application log states the reason")
	}
	return nil
}

// The C functions of the process end observation, which purego makes once: the library calls processEnded with the context and
// the reason of each end, and processEndReleased once when the observation ends with the web view.
var processEndCallbacks = sync.OnceValues(func() (uintptr, uintptr) {
	return purego.NewCallback(processEnded), purego.NewCallback(processEndReleased)
})

// processEnded gives the reason of an end of the web process to the receiver of the context.
func processEnded(context uintptr, reason *byte) {
	handles.Handle(context).Value().(func(string))(goString(reason))
}

// processEndReleased deletes the receiver of the context.
func processEndReleased(context uintptr) {
	handles.Handle(context).Delete()
}

// ObserveWebviewProcessEnd calls ended with the reason each time the web process of the WebKitWebView webview ends
// (webview_process_end.h), on the thread of the default main context. The observation ends with the web view, and the library then
// releases ended. A framework adapter observes each web view that it creates, because no framework on Linux reports the end.
func ObserveWebviewProcessEnd(webview unsafe.Pointer, ended func(reason string)) error {
	endedCallback, releaseCallback := processEndCallbacks()
	handle := handles.NewHandle(ended)
	if !mainSpWebviewObserveProcessEnd(uintptr(webview), endedCallback, releaseCallback, uintptr(handle)) {
		handle.Delete()
		return errors.New("the end of the web process cannot be observed: the view is no web view")
	}
	return nil
}

// ObserveMainPageEnd calls ended with the reason each time the web process of the main web view of window ends, as
// ObserveWebviewProcessEnd does. The framework adapters of the Go host give no handle of their web view, so it registers the main
// web view of window as SetMainWebview does, which changes nothing when the host registered it before, and observes the registered
// web view.
func ObserveMainPageEnd(window platform.Window, ended func(reason string)) error {
	if err := (implementation{}).SetMainWebview(window); err != nil {
		return err
	}
	main, err := implementation{}.MainWebview(window)
	if err != nil {
		return err
	}
	return ObserveWebviewProcessEnd(main, ended)
}

// dispatcher passes the commits and the messages of the native web views to the receivers of the last created web view; the host
// passes the same receivers to every web view.
var dispatcher platform.Dispatcher

// terminated receives the end of the web process of a native web view; the host passes the same function to every web view, as
// it does the receivers of the dispatcher.
var terminated func(identifier uint64)

// nativeCommitted is the callback native_committed: the main frame of the web view identifier committed the document at url.
func nativeCommitted(identifier uint64, url *byte) {
	dispatcher.Commit(identifier, goString(url))
}

// nativeMessage is the callback native_message: the document of the web view identifier sent message.
func nativeMessage(identifier uint64, message *byte) {
	dispatcher.Message(identifier, goString(message))
}

// nativeTerminated is the callback native_terminated: the web process of the web view identifier ended.
func nativeTerminated(identifier uint64) {
	if receiver := terminated; receiver != nil {
		routine.Go("webview-terminated", func() { receiver(identifier) })
	}
}

// CreateWebview creates a native web view in the window composition of the main web view of window. The library writes the reason
// of a refusal to the application log.
func (implementation) CreateWebview(window platform.Window, options platform.WebviewOptions) (unsafe.Pointer, error) {
	dispatcher.Handle(options.Receive, options.Committed)
	terminated = options.Terminated
	view := nativeWebviewCreate(uintptr(window), options.Identifier, options.Name, options.Script, options.X, options.Y,
		options.Width, options.Height, options.Hidden, options.Transparent)
	if view == nil {
		return nil, errors.New("cannot create a native webview in this window: the application log states the reason")
	}
	return view, nil
}

// NavigateWebview opens url relative to the address of the main page, and returns false for an address that does not resolve.
func (implementation) NavigateWebview(view unsafe.Pointer, url string) bool {
	return nativeWebviewNavigate(view, url)
}

// SetWebviewBounds places view at the frame in the coordinates of the page of the main web view.
func (implementation) SetWebviewBounds(view unsafe.Pointer, x, y, width, height float64) {
	nativeWebviewBounds(view, x, y, width, height)
}

// SetWebviewHidden hides or shows view.
func (implementation) SetWebviewHidden(view unsafe.Pointer, hidden bool) {
	nativeWebviewHidden(view, hidden)
}

// SetWebviewBackground sets window.__soksakBackground of the document of view, and of each later document at its commit.
func (implementation) SetWebviewBackground(view unsafe.Pointer, enabled bool) {
	nativeWebviewBackground(view, enabled)
}

// EvaluateScript runs script in the document of view; the library writes an exception of the script to the application log.
func (implementation) EvaluateScript(view unsafe.Pointer, script string) {
	nativeWebviewEval(view, script)
}

// CloseWebview ends the input registration of view and removes it from its window.
func (implementation) CloseWebview(view unsafe.Pointer) { nativeWebviewClose(view) }

// ConfigureModal rounds the corners of the modal view with radius and gives it title for accessibility.
func (implementation) ConfigureModal(view unsafe.Pointer, title string, radius float64) {
	modalViewConfigure(view, title, radius)
}

// FocusModal raises the modal view and gives it the keyboard, or, when take is false, returns the keyboard to the last move that
// the host asked for.
func (implementation) FocusModal(view unsafe.Pointer, take bool) {
	value := int32(0)
	if take {
		value = 1
	}
	modalViewFocus(view, value)
}
