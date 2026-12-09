//go:build windows

package windows

// The image regions of the surface hosts on Windows (docs/spec/native-surfaces.md#image-regions-on-windows). The view of a region is a
// layered child window of the class imageRegionClass beside its surface host: a child of the parent of the host, directly above the
// host. A child window of the host would compose over the opaque pixels of the host instead of the page below it, so the view is no
// child of the host, and the host carries it instead: each region of the host is set again whenever the host sets its own window
// region, when the host shows or hides, and when the host is raised, and the destruction of the host destroys its views. Call every
// function on the UI thread, which owns the windows.

import (
	"errors"
	"fmt"
	"math"
	"strings"
	"sync"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// imageRegionClass is the class of the views of the image regions.
const imageRegionClass = "soksak-image-region"

const gwHwndPrev = 3

var procOffsetRgn = gdi32.NewProc("OffsetRgn")

// imageRegion is the state of one image region.
type imageRegion struct {
	// window is the view and host the surface host that carries it.
	window, host uintptr
	name         string
	event        func(string)
	released     func(generation, raster uint64, sequence int)
	// left, top, right and bottom are the placed insets of the region in CSS pixels of the page of the surface.
	left, top, right, bottom float64
	// wanted tells whether the placement shows the region, placed whether it was placed, and background whether a dialog is open.
	wanted, placed, background bool
	// edges is the frame of the view in the pixels of its host, from its last placement.
	edges rect
}

// imageRegions holds each image region that exists, by its view.
var imageRegions = struct {
	sync.Mutex
	of map[uintptr]*imageRegion
}{of: map[uintptr]*imageRegion{}}

// imageOf returns the image region of image, or an error that names what for a handle that names no region, such as a closed region.
func imageOf(image unsafe.Pointer, what string) (*imageRegion, error) {
	window := pointerWindow(image)
	imageRegions.Lock()
	defer imageRegions.Unlock()
	if region := imageRegions.of[window]; region != nil {
		return region, nil
	}
	return nil, fmt.Errorf("image region: %s: %#x is no image region", what, window)
}

// imagesOf returns the image regions that host carries.
func imagesOf(host uintptr) []*imageRegion {
	imageRegions.Lock()
	defer imageRegions.Unlock()
	var regions []*imageRegion
	for _, region := range imageRegions.of {
		if region.host == host {
			regions = append(regions, region)
		}
	}
	return regions
}

// registerImageRegionClass registers the class of the views once.
var registerImageRegionClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(imageRegionClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(imageRegionProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", imageRegionClass, err)
	}
	return nil
})

// imageRegionProc is the window procedure of a view: it forgets its region at its destruction.
func imageRegionProc(window, message, wParam, lParam uintptr) uintptr {
	if message == wmNcDestroy {
		imageRegions.Lock()
		delete(imageRegions.of, window)
		imageRegions.Unlock()
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// insertAbove returns the window after which SetWindowPos places a window directly above host: the window above host, or HWND_TOP when
// host is the top window.
func insertAbove(host uintptr) uintptr {
	if above := relatedWindow(host, gwHwndPrev); above != 0 {
		return above
	}
	return hwndTop
}

// CreateImage creates the hidden view of an image region named name beside the surface host surface, directly above the host. event
// receives the events of the region, and released, when it is given, the frames that a region in the lease mode stops holding.
func (implementation) CreateImage(surface unsafe.Pointer, name string, event func(string),
	released func(generation, raster uint64, sequence int)) (unsafe.Pointer, error) {
	host, err := surfaceOf(surface, "image region: the surface")
	if err != nil {
		return nil, err
	}
	if name == "" || strings.ContainsRune(name, 0) || event == nil {
		return nil, errors.New("image region: an image region needs a name without NUL and an event receiver")
	}
	if err := registerImageRegionClass(); err != nil {
		return nil, fmt.Errorf("image region: %w", err)
	}
	class, err := sys.UTF16PtrFromString(imageRegionClass)
	if err != nil {
		return nil, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return nil, fmt.Errorf("image region module: %w", err)
	}
	refusal := func(err error) error {
		return fmt.Errorf("image region: the layered view beside the host %#x: %w; a layered child window needs the declaration of "+
			"Windows 8 or later in the manifest of the application", host.window, err)
	}
	created, _, err := procCreateWindowExW.Call(wsExLayered, uintptr(unsafe.Pointer(class)), 0, wsChild|wsClipSiblings, 0, 0, 0, 0,
		host.parent, 0, instance, 0)
	if created == 0 {
		return nil, refusal(err)
	}
	fail := func(err error) (unsafe.Pointer, error) {
		// default: the view that this function created is destroyed, and its window procedure forgets it.
		procDestroyWindow.Call(created)
		return nil, err
	}
	// default: GetWindowLongPtrW of a window that exists answers its extended style.
	if style, _, _ := procGetWindowLongPtrW.Call(created, gwlExStyle); style&wsExLayered == 0 {
		return fail(refusal(errors.New("the system dropped WS_EX_LAYERED")))
	}
	region := &imageRegion{window: created, host: host.window, name: name, event: event, released: released}
	imageRegions.Lock()
	imageRegions.of[created] = region
	imageRegions.Unlock()
	if placed, _, err := procSetWindowPos.Call(created, insertAbove(host.window), 0, 0, 0, 0,
		swpNoMove|swpNoSize|swpNoActivate); placed == 0 {
		return fail(fmt.Errorf("image region order: %w", err))
	}
	return windowPointer(created), nil
}

// PlaceImage places image at the insets left, top, right and bottom of its surface in CSS pixels, and shows it when visible is true
// and it has a pixel on each side while its host shows.
func (implementation) PlaceImage(image unsafe.Pointer, left, top, right, bottom float64, visible bool) {
	if err := placeImage(image, left, top, right, bottom, visible); err != nil {
		reportSurface(err)
	}
}

func placeImage(image unsafe.Pointer, left, top, right, bottom float64, visible bool) error {
	region, err := imageOf(image, "the place")
	if err != nil {
		return err
	}
	for _, inset := range []float64{left, top, right, bottom} {
		if math.IsNaN(inset) || math.IsInf(inset, 0) {
			return errors.New("image region: the insets of an image region are not finite")
		}
	}
	host, err := surfaceOf(windowPointer(region.host), "image region: the host")
	if err != nil {
		return err
	}
	imageRegions.Lock()
	region.left, region.top, region.right, region.bottom = left, top, right, bottom
	region.wanted, region.placed = visible, true
	imageRegions.Unlock()
	return host.carry(region)
}

// carryImages sets each image region of the host again from the place, the show and the cut of the host.
func (h *surfaceHost) carryImages() error {
	var failures []error
	for _, region := range imagesOf(h.window) {
		if err := h.carry(region); err != nil {
			failures = append(failures, err)
		}
	}
	// The shadow host of a host of layer 20 lies beside it as its image views do, so it takes its place and its show here.
	if err := h.carryShadow(); err != nil {
		failures = append(failures, err)
	}
	return errors.Join(failures...)
}

// raiseImages places each image view of the host directly above it, after a raise of the host.
func (h *surfaceHost) raiseImages() error {
	for _, region := range imagesOf(h.window) {
		if placed, _, err := procSetWindowPos.Call(region.window, insertAbove(h.window), 0, 0, 0, 0,
			swpNoMove|swpNoSize|swpNoActivate); placed == 0 {
			return fmt.Errorf("image region order: %w", err)
		}
	}
	return nil
}

// carry places the view of region at its insets in the frame of the host, gives it the cut of the host as its window region, and shows
// it when the region is wanted, has a pixel on each side and its host shows.
func (h *surfaceHost) carry(region *imageRegion) error {
	imageRegions.Lock()
	left, top, right, bottom, wanted, placed := region.left, region.top, region.right, region.bottom, region.wanted, region.placed
	imageRegions.Unlock()
	if !placed {
		return nil
	}
	frame, err := windowRect(h.window)
	if err != nil {
		return err
	}
	scale, err := h.scale()
	if err != nil {
		return err
	}
	width, height := frame.right-frame.left, frame.bottom-frame.top
	edges := rect{left: int32(math.Round(left * scale)), top: int32(math.Round(top * scale))}
	edges.right = max(width-int32(math.Round(right*scale)), edges.left)
	edges.bottom = max(height-int32(math.Round(bottom*scale)), edges.top)
	at := [2]int32{frame.left, frame.top}
	if done, _, err := procScreenToClient.Call(h.parent, uintptr(unsafe.Pointer(&at))); done == 0 {
		return fmt.Errorf("image region: the place of the host %#x: %w", h.window, err)
	}
	if done, _, err := procSetWindowPos.Call(region.window, 0, uintptr(at[0]+edges.left), uintptr(at[1]+edges.top),
		uintptr(edges.right-edges.left), uintptr(edges.bottom-edges.top), swpNoZOrder|swpNoActivate); done == 0 {
		return fmt.Errorf("image region: the frame of %#x: %w", region.window, err)
	}
	imageRegions.Lock()
	region.edges = edges
	imageRegions.Unlock()
	// The cut starts as the frame of the view in the pixels of the host, so the window region of the view lies within the view.
	cut, _, err := procCreateRectRgn.Call(uintptr(edges.left), uintptr(edges.top), uintptr(edges.right), uintptr(edges.bottom))
	if cut == 0 {
		return fmt.Errorf("image region: the region of %#x: %w", region.window, err)
	}
	// default: DeleteObject of a region that this function made frees it, and its result names only whether it was one.
	deleteRegion := func() { procDeleteObject.Call(cut) }
	if err := h.cut(cut, width, height); err != nil {
		deleteRegion()
		return err
	}
	// default: OffsetRgn answers the kind of the region, ERROR (0) only for an invalid region, which this one is not.
	procOffsetRgn.Call(cut, uintptr(-edges.left), uintptr(-edges.top))
	// The system owns the region after SetWindowRgn succeeded.
	if done, _, err := procSetWindowRgn.Call(region.window, cut, 1); done == 0 {
		deleteRegion()
		return fmt.Errorf("image region: the region of %#x: %w", region.window, err)
	}
	// default: GetWindowLongPtrW of a window that exists answers its style.
	hostStyle, _, _ := procGetWindowLongPtrW.Call(h.window, gwlStyle)
	shows := wanted && edges.right-edges.left >= 1 && edges.bottom-edges.top >= 1 && hostStyle&wsVisibleStyle != 0
	// default: GetWindowLongPtrW of a window that exists answers its style.
	style, _, _ := procGetWindowLongPtrW.Call(region.window, gwlStyle)
	if shows != (style&wsVisibleStyle != 0) {
		command := uintptr(swHide)
		if shows {
			command = swShowNA
		}
		// default: ShowWindow answers whether the window was visible before, not a failure.
		procShowWindow.Call(region.window, command)
	}
	return nil
}

// RasterImage returns the size of the view of a placed region in pixels and the scale of its window, or false for a region that is
// not placed or has no pixel on a side.
func (implementation) RasterImage(image unsafe.Pointer) (int, int, float64, bool) {
	width, height, scale, err := rasterImage(image)
	if err != nil {
		reportSurface(err)
		return 0, 0, 0, false
	}
	return width, height, scale, width >= 1 && height >= 1
}

func rasterImage(image unsafe.Pointer) (int, int, float64, error) {
	region, err := imageOf(image, "the raster")
	if err != nil {
		return 0, 0, 0, err
	}
	host, err := surfaceOf(windowPointer(region.host), "image region: the host")
	if err != nil {
		return 0, 0, 0, err
	}
	scale, err := host.scale()
	if err != nil {
		return 0, 0, 0, err
	}
	imageRegions.Lock()
	defer imageRegions.Unlock()
	if !region.placed {
		return 0, 0, scale, nil
	}
	return int(region.edges.right - region.edges.left), int(region.edges.bottom - region.edges.top), scale, nil
}

// SurfacePlacedImage tells whether the surface host of image has a pixel on each side.
func (implementation) SurfacePlacedImage(image unsafe.Pointer) bool {
	placed, err := surfacePlacedImage(image)
	if err != nil {
		reportSurface(err)
	}
	return placed
}

func surfacePlacedImage(image unsafe.Pointer) (bool, error) {
	region, err := imageOf(image, "the surface place")
	if err != nil {
		return false, err
	}
	frame, err := windowRect(region.host)
	if err != nil {
		return false, err
	}
	return frame.right-frame.left >= 1 && frame.bottom-frame.top >= 1, nil
}

// SetImageBackground sets the background state of image, which darkens its frame while a dialog is open.
func (implementation) SetImageBackground(image unsafe.Pointer, enabled bool) {
	region, err := imageOf(image, "the background")
	if err != nil {
		reportSurface(err)
		return
	}
	imageRegions.Lock()
	region.background = enabled
	imageRegions.Unlock()
}

// FactsImage returns the facts of image as the JSON of the other systems: its frame in the page of its surface, its show, placement,
// scale, focus and background state, and the bounds and scale of its layer.
func (implementation) FactsImage(image unsafe.Pointer) (string, error) {
	region, err := imageOf(image, "the facts")
	if err != nil {
		return "", err
	}
	host, err := surfaceOf(windowPointer(region.host), "image region: the host")
	if err != nil {
		return "", err
	}
	scale, err := host.scale()
	if err != nil {
		return "", err
	}
	surfaceHosts.Lock()
	frame := host.frame
	surfaceHosts.Unlock()
	imageRegions.Lock()
	edges, placed, background := region.edges, region.placed, region.background
	imageRegions.Unlock()
	// default: IsWindowVisible and GetFocus answer a state and set no error that GetLastError reads.
	visible, _, _ := procIsWindowVisible.Call(region.window)
	// default: GetFocus answers the focus window of the thread and sets no error that GetLastError reads.
	focus, _, _ := procGetFocus.Call()
	width, height := float64(edges.right-edges.left)/scale, float64(edges.bottom-edges.top)/scale
	return fmt.Sprintf(`{"frame":{"x":%.1f,"y":%.1f,"width":%.1f,"height":%.1f},"visible":%t,"placed":%t,"surfaceScale":%.2f,`+
		`"focused":%t,"blurred":%t,"layer":{"bounds":{"x":0,"y":0,"width":%.1f,"height":%.1f},"contentsScale":%.2f},"error":null}`,
		frame.X+float64(edges.left)/scale, frame.Y+float64(edges.top)/scale, width, height, visible != 0, placed, scale,
		focus == region.window, background, width, height, scale), nil
}

// CloseImage destroys the view of image.
func (implementation) CloseImage(image unsafe.Pointer) {
	region, err := imageOf(image, "the close")
	if err != nil {
		reportSurface(err)
		return
	}
	if destroyed, _, err := procDestroyWindow.Call(region.window); destroyed == 0 {
		reportSurface(fmt.Errorf("image region: the close of %#x: %w", region.window, err))
	}
}

// closeImagesOf destroys the views of the regions that host carries, at the destruction of host.
func closeImagesOf(host uintptr) {
	for _, region := range imagesOf(host) {
		if destroyed, _, err := procDestroyWindow.Call(region.window); destroyed == 0 {
			reportSurface(fmt.Errorf("image region: the close of %#x with its host: %w", region.window, err))
		}
	}
}
