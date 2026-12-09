//go:build windows

package windows

// The surface hosts of a window on Windows (docs/spec/native-surfaces.md#surface-hosts-on-windows). A surface host is a hidden child
// window of the class surfaceHostClass in the top-level window of a window with a registered main web view, or in the native view of a
// window without one. Its native content is made of its child windows, which Windows moves, hides, clips and destroys with it. Its
// window region is the union of its shown child windows, cut to its clip and without its visible DOM overlays, so the page of the main web view shows and takes the pointer
// wherever the host shows no content. The host watches each child window of its thread through a subclass procedure and sets the
// region again when the child is placed, shown, hidden or destroyed. Call every function on the UI thread, which owns the windows.

import (
	"errors"
	"fmt"
	"math"
	"os"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

// surfaceHostClass is the class of the surface hosts.
const surfaceHostClass = "soksak-surface-host"

const (
	hwndTop                 = 0
	swHide                  = 0
	swShowNA                = 8
	swpShowWindow           = 0x0040
	swpHideWindow           = 0x0080
	wmShowWindow            = 0x0018
	wmWindowPosChanged      = 0x0047
	wmNcDestroy             = 0x0082
	wsVisibleStyle          = 0x10000000
	rgnAnd                  = 1
	rgnOr                   = 2
	controllerGetParentWin  = 21
	surfaceContentSubclass  = 0x736f6b63
	windowOverlaysSubclass  = 0x736f6b6f
	surfaceContentUnchanged = 0
	surfaceContentShown     = 1
	surfaceContentHidden    = 2
	surfaceContentGone      = 3
)

var (
	procGetWindowThreadProcessId   = user32.NewProc("GetWindowThreadProcessId")
	procDestroyWindow              = user32.NewProc("DestroyWindow")
	procSetWindowLongPtrW          = user32.NewProc("SetWindowLongPtrW")
	procSetLayeredWindowAttributes = user32.NewProc("SetLayeredWindowAttributes")
)

const (
	wsExLayered = 0x00080000
	lwaAlpha    = 0x2
)

// windowPos is the WINDOWPOS of a WM_WINDOWPOSCHANGED.
type windowPos struct {
	window, insertAfter uintptr
	x, y, width, height int32
	flags               uint32
}

// surfaceHost is the state of one surface host.
type surfaceHost struct {
	// window is the host, parent the window that holds the hosts of its window, and top that top-level window.
	window, parent, top uintptr
	// inMainPage tells whether the frame of the host is in the page of the main web view of top; otherwise it is in the client area of
	// the native view.
	inMainPage bool
	// layer is the layer of the seat of its surface, 0 before the host gives one, and turn the turn in which the host took it: the hosts
	// of a parent stand in the order of their layers and the hosts of one layer in the order of their turns.
	layer int
	turn  uint64
	// shadow is the shadow host of a host of layer 20, or 0, and shadowSize the size in pixels of the shadow that it draws.
	shadow     uintptr
	shadowSize [2]int32
	// frame is the placed frame in device-independent pixels.
	frame platform.Rect
	// clipped tells whether the host has a clip, and clip is that clip in the pixels of the host.
	clipped bool
	clip    rect
	// overlays are the DOM overlays of the page of the surface, as insets of the frame in device-independent pixels; the region leaves
	// out each visible one.
	overlays []platform.DOMOverlay
}

// surfaceHosts holds each surface host that exists, by its window.
var surfaceHosts = struct {
	sync.Mutex
	of map[uintptr]*surfaceHost
}{of: map[uintptr]*surfaceHost{}}

// windowOverlays holds the window overlays of each window that has them, by that window, in device-independent pixels of the page of its
// main web view.
var windowOverlays = struct {
	sync.Mutex
	of map[uintptr][]platform.WindowOverlay
}{of: map[uintptr][]platform.WindowOverlay{}}

// windowPointer gives the handle of a window as the pointer of the platform interface. A window handle is an integer that the system
// gives, not an address, and it passes through memory, because no conversion of an integer to a pointer is valid.
func windowPointer(window uintptr) unsafe.Pointer { return *(*unsafe.Pointer)(unsafe.Pointer(&window)) }

// pointerWindow is the window handle that windowPointer gave as a pointer.
func pointerWindow(pointer unsafe.Pointer) uintptr { return *(*uintptr)(unsafe.Pointer(&pointer)) }

// surfaceOf returns the surface host of surface, or an error that names what for a handle that names no surface host, such as a host
// that was destroyed.
func surfaceOf(surface unsafe.Pointer, what string) (*surfaceHost, error) {
	window := pointerWindow(surface)
	surfaceHosts.Lock()
	defer surfaceHosts.Unlock()
	if host := surfaceHosts.of[window]; host != nil {
		return host, nil
	}
	return nil, fmt.Errorf("%s: %#x is no surface host", what, window)
}

// reportSurface writes the failure of a surface operation without an error result to standard error.
func reportSurface(err error) {
	fmt.Fprintf(os.Stderr, "surface host: %v\n", err)
}

// registerSurfaceHostClass registers the class of the surface hosts once.
var registerSurfaceHostClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(surfaceHostClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(surfaceHostProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", surfaceHostClass, err)
	}
	return nil
})

// surfaceHostProc is the window procedure of a surface host: it watches each child window of its thread from its creation, sets the
// region again when a child window is created or destroyed and when the host shows, and forgets the host at its destruction. A show of
// a child window while the host is hidden only sets the style of the child, without WM_WINDOWPOSCHANGED, so the show of the host reads
// the shown child windows again.
func surfaceHostProc(window, message, wParam, lParam uintptr) uintptr {
	switch message {
	case wmParentNotify:
		switch wParam & 0xffff {
		case wmCreate:
			watchSurfaceContent(window, lParam)
			setSurfaceRegion(window, lParam, surfaceContentUnchanged)
		case wmDestroy:
			setSurfaceRegion(window, lParam, surfaceContentGone)
		}
	case wmShowWindow:
		if wParam != 0 {
			setSurfaceRegion(window, 0, surfaceContentUnchanged)
		}
	case wmNcDestroy:
		surfaceHosts.Lock()
		var shadow uintptr
		if host := surfaceHosts.of[window]; host != nil {
			shadow = host.shadow
		}
		delete(surfaceHosts.of, window)
		surfaceHosts.Unlock()
		// The shadow host is a sibling of the host, so the destruction of the host does not destroy it.
		if shadow != 0 {
			// default: DestroyWindow of the shadow host of a host that ends answers whether it was destroyed; a shadow host that is gone
			// already needs nothing more.
			procDestroyWindow.Call(shadow)
		}
		closeImagesOf(window)
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// watchSurfaceContent subclasses child, a new child window of host, when it belongs to the thread of the host, so its placement, show
// and hide set the region of host again. A child window of another thread cannot be subclassed; its creation and destruction still set
// the region.
func watchSurfaceContent(host, child uintptr) {
	// default: GetWindowThreadProcessId of a window answers its thread, and its error holds nothing.
	if thread, _, _ := procGetWindowThreadProcessId.Call(child, 0); uint32(thread) != sys.GetCurrentThreadId() {
		return
	}
	// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
	if done, _, _ := procSetWindowSubclass.Call(child, surfaceContentProc(), surfaceContentSubclass, host); done == 0 {
		reportSurface(fmt.Errorf("the child window %#x of the host %#x was not subclassed, so its placement keeps the region", child, host))
	}
}

// surfaceContentProc is the subclass procedure of a child window of a surface host, whose reference data is the host.
var surfaceContentProc = sync.OnceValue(func() uintptr {
	var procedure uintptr
	procedure = syscall.NewCallback(func(window, message, wParam, lParam, _, host uintptr) uintptr {
		switch message {
		case wmShowWindow:
			// ShowWindow sends WM_SHOWWINDOW with lParam 0 before it changes the style, also while the host is hidden, when no
			// WM_WINDOWPOSCHANGED follows; a show or hide of the parent of the child sends another lParam and changes no style.
			if lParam == 0 {
				state := surfaceContentHidden
				if wParam != 0 {
					state = surfaceContentShown
				}
				setSurfaceRegion(host, window, state)
			}
		case wmWindowPosChanged:
			// The WINDOWPOS is memory of the system, which a copy of the system reads, as readAddress reads COM memory.
			var position windowPos
			// default: RtlMoveMemory returns nothing and sets no error.
			procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&position)), lParam, unsafe.Sizeof(position))
			switch {
			case position.flags&swpShowWindow != 0:
				setSurfaceRegion(host, window, surfaceContentShown)
			case position.flags&swpHideWindow != 0:
				setSurfaceRegion(host, window, surfaceContentHidden)
			case position.flags&(swpNoMove|swpNoSize) != swpNoMove|swpNoSize:
				setSurfaceRegion(host, window, surfaceContentUnchanged)
			}
		case wmNcDestroy:
			// default: the removal of a subclass that the system already removed fails, and the window leaves either way.
			procRemoveWindowSubclass.Call(window, procedure, surfaceContentSubclass)
		}
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
		return result
	})
	return procedure
})

// setSurfaceRegion sets the window region of the surface host window: the union of its shown child windows, cut to its clip. changed is a
// child window whose state the message that calls this function gives, because the window may not show it yet: shown, hidden or gone,
// or unchanged. A failure is written to standard error.
func setSurfaceRegion(window, changed uintptr, state int) {
	surfaceHosts.Lock()
	host := surfaceHosts.of[window]
	surfaceHosts.Unlock()
	if host == nil {
		return
	}
	if err := host.setRegion(changed, state); err != nil {
		reportSurface(err)
	}
}

// relatedWindow returns the window that GetWindow names from window with command, or 0 at the end of the list.
func relatedWindow(window, command uintptr) uintptr {
	// default: GetWindow sets no error that GetLastError reads for the end of the list, so its value is the whole answer.
	related, _, _ := procGetWindow.Call(window, command)
	return related
}

// setRegion sets the window region of the host; changed and state are those of setSurfaceRegion.
func (h *surfaceHost) setRegion(changed uintptr, state int) error {
	origin, err := windowRect(h.window)
	if err != nil {
		return err
	}
	region, _, err := procCreateRectRgn.Call(0, 0, 0, 0)
	if region == 0 {
		return fmt.Errorf("region of the host %#x: %w", h.window, err)
	}
	// default: DeleteObject of a region that this function made frees it, and its result names only whether it was one.
	deleteRegion := func(region uintptr) { procDeleteObject.Call(region) }
	for child := relatedWindow(h.window, gwChild); child != 0; child = relatedWindow(child, gwHwndNext) {
		// default: GetWindowLongPtrW of a window that exists answers its style.
		style, _, _ := procGetWindowLongPtrW.Call(child, gwlStyle)
		shown := style&wsVisibleStyle != 0
		if child == changed {
			switch state {
			case surfaceContentShown:
				shown = true
			case surfaceContentHidden, surfaceContentGone:
				shown = false
			}
		}
		if !shown {
			continue
		}
		frame, err := windowRect(child)
		if err != nil {
			deleteRegion(region)
			return err
		}
		part, _, err := procCreateRectRgn.Call(uintptr(frame.left-origin.left), uintptr(frame.top-origin.top), uintptr(frame.right-origin.left),
			uintptr(frame.bottom-origin.top))
		if part == 0 {
			deleteRegion(region)
			return fmt.Errorf("region of the child window %#x: %w", child, err)
		}
		// default: CombineRgn answers the kind of the region, ERROR (0) only for an invalid region, which the regions above are not.
		procCombineRgn.Call(region, region, part, rgnOr)
		deleteRegion(part)
	}
	if err := h.cut(region, origin.right-origin.left, origin.bottom-origin.top); err != nil {
		deleteRegion(region)
		return err
	}
	if err := h.roundRegion(region, origin.right-origin.left, origin.bottom-origin.top); err != nil {
		deleteRegion(region)
		return err
	}
	// The system owns the region after SetWindowRgn succeeded.
	if done, _, err := procSetWindowRgn.Call(h.window, region, 1); done == 0 {
		deleteRegion(region)
		return fmt.Errorf("region of the host %#x: %w", h.window, err)
	}
	// The image views of the host lie beside it, so they take its place, its show and its cut here (image_region.go).
	carried := h.carryImages()
	if h.inMainPage {
		return carried
	}
	// The region of a native view holds the shown part of each host in it, so it follows the region of the host.
	return errors.Join(carried, setViewRegion(h.parent, 0, surfaceContentUnchanged))
}

// cut cuts region, in the pixels of the host of width × height pixels, to the clip of the host and leaves out its visible DOM overlays
// and the visible window overlays of its top-level window.
func (h *surfaceHost) cut(region uintptr, width, height int32) error {
	// default: DeleteObject of a region that this function made frees it, and its result names only whether it was one.
	deleteRegion := func(region uintptr) { procDeleteObject.Call(region) }
	surfaceHosts.Lock()
	clipped, clip, overlays, frame := h.clipped, h.clip, h.overlays, h.frame
	surfaceHosts.Unlock()
	windowOverlays.Lock()
	shown := windowOverlays.of[h.top]
	windowOverlays.Unlock()
	if clipped {
		part, _, err := procCreateRectRgn.Call(uintptr(clip.left), uintptr(clip.top), uintptr(clip.right), uintptr(clip.bottom))
		if part == 0 {
			return fmt.Errorf("clip of the host %#x: %w", h.window, err)
		}
		// default: CombineRgn answers the kind of the region, ERROR (0) only for an invalid region, which the regions here are not.
		procCombineRgn.Call(region, region, part, rgnAnd)
		deleteRegion(part)
	}
	if len(overlays) == 0 && len(shown) == 0 {
		return nil
	}
	scale, err := h.scale()
	if err != nil {
		return err
	}
	var holes []rect
	for _, overlay := range overlays {
		if overlay.Visible {
			holes = append(holes, overlayEdges(overlay, width, height, scale))
		}
	}
	for _, overlay := range shown {
		if overlay.Visible {
			holes = append(holes, windowOverlayEdges(overlay, frame, scale))
		}
	}
	for _, hole := range holes {
		if hole.right <= hole.left || hole.bottom <= hole.top {
			continue
		}
		part, _, err := procCreateRectRgn.Call(uintptr(hole.left), uintptr(hole.top), uintptr(hole.right), uintptr(hole.bottom))
		if part == 0 {
			return fmt.Errorf("DOM overlay of the host %#x: %w", h.window, err)
		}
		// default: as above.
		procCombineRgn.Call(region, region, part, rgnDiff)
		deleteRegion(part)
	}
	return nil
}

// overlayEdges returns the rectangle of overlay in the pixels of a host of width × height pixels at scale: each inset is rounded to the
// nearest pixel, as the edges of the frame are.
func overlayEdges(overlay platform.DOMOverlay, width, height int32, scale float64) rect {
	return rect{
		left: int32(math.Round(overlay.Left * scale)), top: int32(math.Round(overlay.Top * scale)),
		right: width - int32(math.Round(overlay.Right*scale)), bottom: height - int32(math.Round(overlay.Bottom*scale)),
	}
}

// windowOverlayEdges returns the rectangle of the window overlay overlay in the pixels of a host whose placed frame is frame, at scale:
// the edges of the overlay rounded to the nearest pixels of the page, as the edges of the frame are, less the origin of the frame.
func windowOverlayEdges(overlay platform.WindowOverlay, frame platform.Rect, scale float64) rect {
	edges := pixelEdges(overlay.X, overlay.Y, overlay.W, overlay.H, scale)
	x, y := int32(math.Round(frame.X*scale)), int32(math.Round(frame.Y*scale))
	return rect{left: edges.left - x, top: edges.top - y, right: edges.right - x, bottom: edges.bottom - y}
}

// SetWindowOverlays sets the window overlays of window, the top-level window of a registered main web view
// (docs/spec/native-surfaces.md#surface-hosts-on-windows): the window region of each surface host of the window leaves out each visible
// overlay, so the page of the main web view below the hosts draws and takes the pointer there. A region decides the drawing and the
// pointer of a window together, so an overlay without cut leaves its rectangle out as well. The overlays replace those of the last call
// and stay until the destruction of the window, so a host that is created later leaves them out too. The handle 0, a window that is gone
// and an overlay that is no rectangle are refused, and a refused set leaves the regions unchanged.
func (implementation) SetWindowOverlays(window platform.Window, overlays []platform.WindowOverlay) error {
	if window == 0 {
		return errors.New("cannot set window overlays without a window")
	}
	top := uintptr(window)
	if !windowExists(top) {
		return fmt.Errorf("window overlays: the window %#x is gone", top)
	}
	for index, overlay := range overlays {
		if !isRectangle(overlay.X, overlay.Y, overlay.W, overlay.H) {
			return fmt.Errorf("the window overlay %d of the window %#x is no rectangle", index, top)
		}
	}
	windowOverlays.Lock()
	_, known := windowOverlays.of[top]
	windowOverlays.Unlock()
	if !known {
		// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
		if done, _, _ := procSetWindowSubclass.Call(top, windowOverlaysDestroyed(), windowOverlaysSubclass, 0); done == 0 {
			return fmt.Errorf("the window %#x was not subclassed for its window overlays", top)
		}
	}
	windowOverlays.Lock()
	windowOverlays.of[top] = append([]platform.WindowOverlay{}, overlays...)
	windowOverlays.Unlock()
	surfaceHosts.Lock()
	var hosts []*surfaceHost
	for _, host := range surfaceHosts.of {
		if host.top == top {
			hosts = append(hosts, host)
		}
	}
	surfaceHosts.Unlock()
	var failures []error
	for _, host := range hosts {
		if err := host.setRegion(0, surfaceContentUnchanged); err != nil {
			failures = append(failures, err)
		}
	}
	return errors.Join(failures...)
}

// windowOverlaysDestroyed is the subclass procedure of a window with window overlays: the destruction of the window drops them.
var windowOverlaysDestroyed = sync.OnceValue(func() uintptr {
	var procedure uintptr
	procedure = syscall.NewCallback(func(window, message, wParam, lParam, _, _ uintptr) uintptr {
		if message == wmDestroy {
			windowOverlays.Lock()
			delete(windowOverlays.of, window)
			windowOverlays.Unlock()
			// default: the removal of a subclass that the system already removed fails, and the window leaves either way.
			procRemoveWindowSubclass.Call(window, procedure, windowOverlaysSubclass)
		}
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
		return result
	})
	return procedure
})

// SetSurfaceOverlays sets the DOM overlays of surface: the window region of the host leaves out each visible overlay, so the page of
// the main web view below the host draws and takes the pointer there. An overlay whose insets are not finite refuses the whole set and
// leaves the region unchanged.
func (implementation) SetSurfaceOverlays(surface unsafe.Pointer, overlays []platform.DOMOverlay) error {
	host, err := surfaceOf(surface, "the DOM overlays")
	if err != nil {
		return err
	}
	for index, overlay := range overlays {
		for _, inset := range []float64{overlay.Left, overlay.Top, overlay.Right, overlay.Bottom} {
			if math.IsNaN(inset) || math.IsInf(inset, 0) {
				return fmt.Errorf("the DOM overlay %d of the host %#x has no finite insets", index, host.window)
			}
		}
	}
	surfaceHosts.Lock()
	host.overlays = append([]platform.DOMOverlay(nil), overlays...)
	surfaceHosts.Unlock()
	return host.setRegion(0, surfaceContentUnchanged)
}

// CreateSurface creates a hidden surface host in the window that holds the surface hosts of window: window itself when it has a
// registered main web view, or its native view. The host lies above every child window of that window until it takes its layer
// (SetSurfaceLayer).
func (implementation) CreateSurface(window platform.Window) (unsafe.Pointer, error) {
	top := uintptr(window)
	// default: IsWindow sets no error that GetLastError reads, so its value is the whole answer.
	if valid, _, _ := procIsWindow.Call(top); valid == 0 {
		return nil, fmt.Errorf("surface host: %#x names no window", top)
	}
	host := &surfaceHost{top: top}
	if _, err := mainWebviewOf(window); err == nil {
		host.parent, host.inMainPage = top, true
	} else {
		nativeViews.Lock()
		host.parent = knownNativeView(top)
		nativeViews.Unlock()
		if host.parent == 0 {
			return nil, fmt.Errorf("surface host: the window %#x has no main web view and no native view", top)
		}
	}
	if err := registerSurfaceHostClass(); err != nil {
		return nil, fmt.Errorf("surface host: %w", err)
	}
	name, err := sys.UTF16PtrFromString(surfaceHostClass)
	if err != nil {
		return nil, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return nil, fmt.Errorf("surface host module: %w", err)
	}
	created, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(name)), 0, wsChild|wsClipChildren|wsClipSiblings, 0, 0, 0, 0,
		host.parent, 0, instance, 0)
	if created == 0 {
		return nil, fmt.Errorf("surface host creation: %w", err)
	}
	host.window = created
	surfaceHosts.Lock()
	surfaceHosts.of[created] = host
	surfaceHosts.Unlock()
	// A new host goes to the top of the child windows, directly below the window buttons of a window that has them.
	above := topPlace(host.parent)
	fail := func(err error) (unsafe.Pointer, error) {
		// default: the host that this function created is destroyed, and the window procedure forgets it.
		procDestroyWindow.Call(created)
		return nil, err
	}
	if placed, _, err := procSetWindowPos.Call(created, above, 0, 0, 0, 0, swpNoMove|swpNoSize|swpNoActivate); placed == 0 {
		return fail(fmt.Errorf("surface host order: %w", err))
	}
	if err := host.setRegion(0, surfaceContentUnchanged); err != nil {
		return fail(err)
	}
	return windowPointer(created), nil
}

// layerTurns counts the layers that the surface hosts took, which orders the hosts of one layer.
var layerTurns uint64

// SetSurfaceLayer gives surface the layer of the seat of its surface and places it at the top of that layer: directly below the lowest
// host of a higher layer of its parent, and below its shadow host, or below the window buttons when no host has a higher layer, with its
// image views directly above it and its shadow host directly below it. A host of layer 20 has a shadow host and a rounded region, and a
// host of another layer has neither. The layer that the host holds moves nothing (docs/spec/native-surfaces.md#surface-host-container).
func (implementation) SetSurfaceLayer(surface unsafe.Pointer, layer int) error {
	host, err := surfaceOf(surface, "the layer")
	if err != nil {
		return err
	}
	surfaceHosts.Lock()
	same := host.layer == layer
	surfaceHosts.Unlock()
	if same {
		return nil
	}
	if err := host.standAtTopOf(layer); err != nil {
		return err
	}
	return errors.Join(host.frameLayer(), host.raiseImages(), host.carryShadow())
}

// RaiseSurface places surface at the top of its layer, as a new layer does, with its image views and its shadow host
// (docs/spec/native-surfaces.md#surface-host-container).
func (implementation) RaiseSurface(surface unsafe.Pointer) error {
	host, err := surfaceOf(surface, "the raise")
	if err != nil {
		return err
	}
	surfaceHosts.Lock()
	layer := host.layer
	surfaceHosts.Unlock()
	if err := host.standAtTopOf(layer); err != nil {
		return err
	}
	return errors.Join(host.raiseImages(), host.carryShadow())
}

// standAtTopOf places the host at the top of layer among the hosts of its parent and gives it the next turn: directly below the lowest
// host of a higher layer, or below its shadow host when it has one, or below the window buttons when no host has a higher layer.
func (h *surfaceHost) standAtTopOf(layer int) error {
	// The hosts of a higher layer stand in the order of their layers and turns, so the lowest of them is the first by that order.
	surfaceHosts.Lock()
	var lowest *surfaceHost
	for _, other := range surfaceHosts.of {
		if other == h || other.parent != h.parent || other.layer <= layer {
			continue
		}
		if lowest == nil || other.layer < lowest.layer || (other.layer == lowest.layer && other.turn < lowest.turn) {
			lowest = other
		}
	}
	after := topPlace(h.parent)
	if lowest != nil {
		after = lowest.window
		if lowest.shadow != 0 {
			after = lowest.shadow
		}
	}
	surfaceHosts.Unlock()
	if placed, _, err := procSetWindowPos.Call(h.window, after, 0, 0, 0, 0, swpNoMove|swpNoSize|swpNoActivate); placed == 0 {
		return fmt.Errorf("surface host order: %w", err)
	}
	surfaceHosts.Lock()
	layerTurns++
	h.layer, h.turn = layer, layerTurns
	surfaceHosts.Unlock()
	return nil
}

// CloseSurface destroys surface and with it its content.
func (implementation) CloseSurface(surface unsafe.Pointer) {
	host, err := surfaceOf(surface, "the close")
	if err != nil {
		reportSurface(err)
		return
	}
	if destroyed, _, err := procDestroyWindow.Call(host.window); destroyed == 0 {
		reportSurface(fmt.Errorf("the close of %#x: %w", host.window, err))
	}
}

// scale returns the scale of the window of the host, its DPI over 96.
func (h *surfaceHost) scale() (float64, error) {
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error that GetLastError reads.
	dpi, _, _ := procGetDpiForWindow.Call(h.top)
	if dpi == 0 {
		return 0, fmt.Errorf("the window %#x has no DPI", h.top)
	}
	return float64(dpi) / 96, nil
}

// origin returns the origin of the coordinates of the frame of the host in the client area of its parent, in pixels: the place of the
// main web view, the bounds of its controller in the parent window of the controller as a point (x, y), or the origin of the native view.
func (h *surfaceHost) origin() ([2]int32, error) {
	if !h.inMainPage {
		return [2]int32{}, nil
	}
	view, err := mainWebviewOf(platform.Window(h.top))
	if err != nil {
		return [2]int32{}, err
	}
	bounds, err := view.bounds()
	if err != nil {
		return [2]int32{}, err
	}
	var parent uintptr
	if result := comCall(view.controller, controllerGetParentWin, uintptr(unsafe.Pointer(&parent))); failedResult(result) {
		return [2]int32{}, resultError("get_ParentWindow", result)
	}
	at := [2]int32{bounds.left, bounds.top}
	if done, _, err := procClientToScreen.Call(parent, uintptr(unsafe.Pointer(&at))); done == 0 {
		return [2]int32{}, fmt.Errorf("the place of the main web view: %w", err)
	}
	if done, _, err := procScreenToClient.Call(h.parent, uintptr(unsafe.Pointer(&at))); done == 0 {
		return [2]int32{}, fmt.Errorf("the place of the main web view: %w", err)
	}
	return at, nil
}

// pixelEdges rounds the edges of the rectangle x, y, width, height to the nearest pixels at scale.
func pixelEdges(x, y, width, height, scale float64) rect {
	return rect{
		left: int32(math.Round(x * scale)), top: int32(math.Round(y * scale)),
		right: int32(math.Round((x + width) * scale)), bottom: int32(math.Round((y + height) * scale)),
	}
}

// isRectangle tells whether x, y, width, height is a rectangle with finite values and no negative size.
func isRectangle(x, y, width, height float64) bool {
	for _, value := range []float64{x, y, width, height} {
		if math.IsNaN(value) || math.IsInf(value, 0) {
			return false
		}
	}
	return width >= 0 && height >= 0
}

// SetSurfaceBounds places surface at the frame x, y, width, height in device-independent pixels of the page of the main web view, or of
// the client area of the native view, with each edge rounded to the nearest pixel.
func (implementation) SetSurfaceBounds(surface unsafe.Pointer, x, y, width, height float64) {
	if err := placeSurface(surface, x, y, width, height); err != nil {
		reportSurface(err)
	}
}

func placeSurface(surface unsafe.Pointer, x, y, width, height float64) error {
	host, err := surfaceOf(surface, "the frame")
	if err != nil {
		return err
	}
	if !isRectangle(x, y, width, height) {
		return errors.New("the frame of a surface host is no rectangle")
	}
	scale, err := host.scale()
	if err != nil {
		return err
	}
	origin, err := host.origin()
	if err != nil {
		return err
	}
	edges := pixelEdges(x, y, width, height, scale)
	if placed, _, err := procSetWindowPos.Call(host.window, 0, uintptr(edges.left+origin[0]), uintptr(edges.top+origin[1]),
		uintptr(edges.right-edges.left), uintptr(edges.bottom-edges.top), swpNoZOrder|swpNoActivate); placed == 0 {
		return fmt.Errorf("the frame of %#x: %w", host.window, err)
	}
	surfaceHosts.Lock()
	host.frame = platform.Rect{X: float64(edges.left) / scale, Y: float64(edges.top) / scale, W: float64(edges.right-edges.left) / scale,
		H: float64(edges.bottom-edges.top) / scale}
	surfaceHosts.Unlock()
	// The right and bottom insets of the DOM overlays count from the edges of the frame, so a new size moves their rectangles.
	return host.setRegion(0, surfaceContentUnchanged)
}

// SurfaceFrame returns the placed frame of surface in device-independent pixels, the declared frame rounded to pixels.
func (implementation) SurfaceFrame(surface unsafe.Pointer) platform.Rect {
	host, err := surfaceOf(surface, "the frame read")
	if err != nil {
		reportSurface(err)
		return platform.Rect{}
	}
	surfaceHosts.Lock()
	defer surfaceHosts.Unlock()
	return host.frame
}

// SetSurfaceClip cuts the region of surface to the rectangle x, y, width, height of its own frame when clipped is true, and removes the
// cut when it is false.
func (implementation) SetSurfaceClip(surface unsafe.Pointer, clipped bool, x, y, width, height float64) {
	if err := clipSurface(surface, clipped, x, y, width, height); err != nil {
		reportSurface(err)
	}
}

func clipSurface(surface unsafe.Pointer, clipped bool, x, y, width, height float64) error {
	host, err := surfaceOf(surface, "the clip")
	if err != nil {
		return err
	}
	if clipped && !isRectangle(x, y, width, height) {
		return errors.New("the clip of a surface host is no rectangle")
	}
	scale, err := host.scale()
	if err != nil {
		return err
	}
	surfaceHosts.Lock()
	host.clipped = clipped
	if clipped {
		host.clip = pixelEdges(x, y, width, height, scale)
	}
	surfaceHosts.Unlock()
	return host.setRegion(0, surfaceContentUnchanged)
}

// SetSurfaceHiddenHandle hides surface, or shows it without activating a window or moving the keyboard focus.
func (implementation) SetSurfaceHiddenHandle(surface unsafe.Pointer, hidden bool) {
	host, err := surfaceOf(surface, "the visibility")
	if err != nil {
		reportSurface(err)
		return
	}
	command := uintptr(swShowNA)
	if hidden {
		command = swHide
	}
	// default: ShowWindow answers whether the window was visible before, not a failure.
	procShowWindow.Call(host.window, command)
	// A hidden host sets no region, so its image views take its hide here.
	if err := host.carryImages(); err != nil {
		reportSurface(err)
	}
}

// SetSurfaceAlphaHandle sets the opacity of surface, from 0 to 1: a host below 1 is a layered child window whose constant alpha is the
// opacity rounded to 255 steps, and a host at 1 is no layered window, so the system composes it without the cost of a layered window
// (docs/spec/native-surfaces.md#surface-hosts-on-windows).
func (implementation) SetSurfaceAlphaHandle(surface unsafe.Pointer, alpha float64) {
	if err := setSurfaceAlpha(surface, alpha); err != nil {
		reportSurface(err)
	}
}

func setSurfaceAlpha(surface unsafe.Pointer, alpha float64) error {
	host, err := surfaceOf(surface, "the opacity")
	if err != nil {
		return err
	}
	if math.IsNaN(alpha) || alpha < 0 || alpha > 1 {
		return fmt.Errorf("the opacity %v of the surface host %#x is outside 0 to 1", alpha, host.window)
	}
	// default: GetWindowLongPtrW of a window that exists answers its extended style.
	style, _, _ := procGetWindowLongPtrW.Call(host.window, gwlExStyle)
	if alpha == 1 {
		if style&wsExLayered != 0 {
			// default: SetWindowLongPtrW answers the earlier style, which the read below checks instead.
			procSetWindowLongPtrW.Call(host.window, gwlExStyle, style&^wsExLayered)
		}
		// default: GetWindowLongPtrW of a window that exists answers its extended style.
		if now, _, _ := procGetWindowLongPtrW.Call(host.window, gwlExStyle); now&wsExLayered != 0 {
			return fmt.Errorf("the surface host %#x stays a layered window at the opacity 1", host.window)
		}
		return nil
	}
	if style&wsExLayered == 0 {
		// default: SetWindowLongPtrW answers the earlier style; SetLayeredWindowAttributes below fails for a window without the style.
		procSetWindowLongPtrW.Call(host.window, gwlExStyle, style|wsExLayered)
	}
	if done, _, err := procSetLayeredWindowAttributes.Call(host.window, 0, uintptr(math.Round(alpha*255)), lwaAlpha); done == 0 {
		return fmt.Errorf("the opacity of the surface host %#x: %w; a layered child window needs the declaration of Windows 8 or later in "+
			"the manifest of the application", host.window, err)
	}
	return nil
}

var procMapWindowPoints = user32.NewProc("MapWindowPoints")

// surfaceFacts lists the surface hosts of the top-level window window for its facts, from the bottom to the top of the child windows of
// their parent: {view, x, y, width, height, hidden}, with the window of the host as view and its window rectangle in device-independent
// pixels of the client area of window, which scale gives.
func surfaceFacts(window uintptr, scale float64) ([]any, error) {
	surfaceHosts.Lock()
	parent := uintptr(0)
	ofWindow := map[uintptr]bool{}
	for handle, host := range surfaceHosts.of {
		if host.top == window {
			// Every host of a window has the same parent: its top-level window or its native view.
			parent = host.parent
			ofWindow[handle] = true
		}
	}
	surfaceHosts.Unlock()
	found := []uintptr{}
	for child := relatedWindow(parent, gwChild); parent != 0 && child != 0; child = relatedWindow(child, gwHwndNext) {
		if ofWindow[child] {
			found = append([]uintptr{child}, found...)
		}
	}
	listed := make([]any, 0, len(found))
	for _, host := range found {
		frame, err := windowRect(host)
		if err != nil {
			return nil, err
		}
		// default: MapWindowPoints answers the offset of the mapping; a failure leaves screen coordinates, as of a window at the origin.
		procMapWindowPoints.Call(0, window, uintptr(unsafe.Pointer(&frame)), 2)
		listed = append(listed, map[string]any{
			"view": uint64(host), "x": float64(frame.left) / scale, "y": float64(frame.top) / scale,
			"width": float64(frame.right-frame.left) / scale, "height": float64(frame.bottom-frame.top) / scale,
			"hidden": windowStyle(host)&wsVisibleStyle == 0,
		})
	}
	return listed, nil
}
