//go:build windows

package windows

// The frame of the host of a layer on Windows (docs/spec/native-surfaces.md#surface-host-container): the host of layer 20 cuts its
// window region to a rounded rectangle, and its shadow host, a layered child window that takes no input, stands directly below it and
// draws the shadow of the frame of a layer of canvas 9 of Main.dc.html, 0 14px 40px rgba(20, 24, 40, 0.28), with an alpha for each
// pixel. Call every function on the UI thread, which owns the windows.

import (
	"fmt"
	"math"
	"sync"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// surfaceShadowClass is the class of the shadow hosts.
const surfaceShadowClass = "soksak-surface-shadow"

const (
	wsExTransparent = 0x00000020
	// layerSeat is the layer of a layer seat, whose host draws the frame of a layer.
	layerSeat = 20
	// The radius of the corners of the host of a layer, and the reach of its shadow around the host, in device-independent pixels: the
	// blur of 40 moved down by the offset of 14.
	layerCorner   = 10.0
	shadowSide    = 40.0
	shadowTop     = 26.0
	shadowBottom  = 54.0
	shadowOffset  = 14.0
	shadowBlur    = 40.0
	shadowOpacity = 0.28
)

var procCreateRoundRectRgn = gdi32.NewProc("CreateRoundRectRgn")

// registerSurfaceShadowClass registers the class of the shadow hosts once.
var registerSurfaceShadowClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(surfaceShadowClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(surfaceShadowProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", surfaceShadowClass, err)
	}
	return nil
})

// surfaceShadowProc is the window procedure of a shadow host: its hit test passes the pointer through, as WS_EX_TRANSPARENT does.
func surfaceShadowProc(window, message, wParam, lParam uintptr) uintptr {
	if message == wmNcHitTest {
		return htTransparent
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// frameLayer gives a host of layer 20 its shadow host and takes it from a host of another layer; the region of the host is cut to its
// rounded rectangle by setRegion.
func (h *surfaceHost) frameLayer() error {
	surfaceHosts.Lock()
	framed, shadow := h.layer == layerSeat, h.shadow
	surfaceHosts.Unlock()
	if !framed {
		if shadow != 0 {
			surfaceHosts.Lock()
			h.shadow, h.shadowSize = 0, [2]int32{}
			surfaceHosts.Unlock()
			if destroyed, _, err := procDestroyWindow.Call(shadow); destroyed == 0 {
				return fmt.Errorf("the shadow host of %#x: %w", h.window, err)
			}
		}
		return h.setRegion(0, surfaceContentUnchanged)
	}
	if shadow == 0 {
		if err := registerSurfaceShadowClass(); err != nil {
			return fmt.Errorf("shadow host: %w", err)
		}
		name, err := sys.UTF16PtrFromString(surfaceShadowClass)
		if err != nil {
			return err
		}
		instance, _, err := procGetModuleHandleW.Call(0)
		if instance == 0 {
			return fmt.Errorf("shadow host module: %w", err)
		}
		created, _, err := procCreateWindowExW.Call(wsExLayered|wsExTransparent, uintptr(unsafe.Pointer(name)), 0,
			wsChild|wsClipSiblings, 0, 0, 0, 0, h.parent, 0, instance, 0)
		if created == 0 {
			return fmt.Errorf("shadow host creation: %w", err)
		}
		surfaceHosts.Lock()
		h.shadow = created
		surfaceHosts.Unlock()
	}
	return h.setRegion(0, surfaceContentUnchanged)
}

// roundRegion cuts region, in the pixels of the host of width × height pixels, to the rounded rectangle of a host of layer 20.
func (h *surfaceHost) roundRegion(region uintptr, width, height int32) error {
	surfaceHosts.Lock()
	framed := h.layer == layerSeat
	surfaceHosts.Unlock()
	if !framed {
		return nil
	}
	scale, err := h.scale()
	if err != nil {
		return err
	}
	// CreateRoundRectRgn leaves out the right and the bottom edge of its rectangle, so the rectangle reaches one pixel further, and it
	// takes the width and the height of the ellipse of a corner.
	diameter := int32(math.Round(2 * layerCorner * scale))
	round, _, err := procCreateRoundRectRgn.Call(0, 0, uintptr(width+1), uintptr(height+1), uintptr(diameter), uintptr(diameter))
	if round == 0 {
		return fmt.Errorf("rounded region of the host %#x: %w", h.window, err)
	}
	// default: CombineRgn answers the kind of the region, ERROR (0) only for an invalid region, which the regions here are not.
	procCombineRgn.Call(region, region, round, rgnAnd)
	// default: DeleteObject of a region that this function made frees it, and its result names only whether it was one.
	procDeleteObject.Call(round)
	return nil
}

// carryShadow places the shadow host of the host directly below it at its frame widened by the reach of the shadow, shows it while the
// host shows, and draws the shadow again when its size changed.
func (h *surfaceHost) carryShadow() error {
	surfaceHosts.Lock()
	shadow, drawn := h.shadow, h.shadowSize
	surfaceHosts.Unlock()
	if shadow == 0 {
		return nil
	}
	scale, err := h.scale()
	if err != nil {
		return err
	}
	frame, err := windowRect(h.window)
	if err != nil {
		return err
	}
	at := [2]int32{frame.left, frame.top}
	if done, _, err := procScreenToClient.Call(h.parent, uintptr(unsafe.Pointer(&at))); done == 0 {
		return fmt.Errorf("the place of the host %#x: %w", h.window, err)
	}
	side, top, bottom := int32(math.Round(shadowSide*scale)), int32(math.Round(shadowTop*scale)), int32(math.Round(shadowBottom*scale))
	width, height := frame.right-frame.left+2*side, frame.bottom-frame.top+top+bottom
	// default: GetWindowLongPtrW of a window that exists answers its style.
	style, _, _ := procGetWindowLongPtrW.Call(h.window, gwlStyle)
	flags := uintptr(swpNoActivate | swpHideWindow)
	if style&wsVisibleStyle != 0 {
		flags = swpNoActivate | swpShowWindow
	}
	if placed, _, err := procSetWindowPos.Call(shadow, h.window, uintptr(at[0]-side), uintptr(at[1]-top), uintptr(width), uintptr(height),
		flags); placed == 0 {
		return fmt.Errorf("the shadow host of %#x: %w", h.window, err)
	}
	if drawn == [2]int32{width, height} || width <= 0 || height <= 0 {
		return nil
	}
	if err := paintShadow(shadow, width, height, scale); err != nil {
		return fmt.Errorf("the shadow host of %#x: %w", h.window, err)
	}
	surfaceHosts.Lock()
	h.shadowSize = [2]int32{width, height}
	surfaceHosts.Unlock()
	return nil
}

// shadowPixels returns the premultiplied B, G, R, A pixels of a shadow of width × height pixels at scale: the shadow of the rounded
// rectangle that lies inside it at the reach of the shadow, moved down by the offset, blurred as CSS blurs a shadow, by a Gaussian of
// half the blur as its deviation.
func shadowPixels(width, height int32, scale float64) []uint32 {
	pixels := make([]uint32, int(width)*int(height))
	left, top := shadowSide*scale, (shadowTop+shadowOffset)*scale
	right, bottom := float64(width)-shadowSide*scale, float64(height)-(shadowBottom-shadowOffset)*scale
	radius, deviation := layerCorner*scale, shadowBlur/2*scale
	for y := range height {
		for x := range width {
			// The signed distance of the centre of the pixel to the rounded rectangle, negative inside it.
			px, py := float64(x)+0.5, float64(y)+0.5
			dx := math.Max(math.Max(left+radius-px, px-(right-radius)), 0)
			dy := math.Max(math.Max(top+radius-py, py-(bottom-radius)), 0)
			inner := math.Min(math.Max(math.Max(left+radius-px, px-(right-radius)), math.Max(top+radius-py, py-(bottom-radius))), 0)
			distance := math.Hypot(dx, dy) + inner - radius
			coverage := 0.5 * math.Erfc(distance/(deviation*math.Sqrt2))
			alpha := uint32(math.Round(shadowOpacity * coverage * 255))
			channel := func(value uint32) uint32 { return (value*alpha + 127) / 255 }
			pixels[int(y)*int(width)+int(x)] = alpha<<24 | channel(20)<<16 | channel(24)<<8 | channel(40)
		}
	}
	return pixels
}

// paintShadow gives the shadow host its pixels through UpdateLayeredWindow.
func paintShadow(shadow uintptr, width, height int32, scale float64) error {
	section, err := newDIBSection(width, height)
	if err != nil {
		return err
	}
	defer section.free()
	section.setPixels(shadowPixels(width, height, scale))
	screen, _, err := procGetDC.Call(0)
	if screen == 0 {
		return fmt.Errorf("screen: %w", err)
	}
	// default: ReleaseDC of the context of the screen that GetDC gave answers whether it was released, which nothing else needs.
	defer procReleaseDC.Call(0, screen)
	size := [2]int32{width, height}
	origin := [2]int32{}
	// BLENDFUNCTION: AC_SRC_OVER, no flags, the constant alpha 255 and AC_SRC_ALPHA, the per-pixel alpha of premultiplied pixels.
	blend := uint32(255<<16 | 1<<24)
	if updated, _, err := procUpdateLayeredWindow.Call(shadow, screen, 0, uintptr(unsafe.Pointer(&size)), section.context,
		uintptr(unsafe.Pointer(&origin)), 0, uintptr(unsafe.Pointer(&blend)), ulwAlpha); updated == 0 {
		return fmt.Errorf("UpdateLayeredWindow: %w", err)
	}
	return nil
}
