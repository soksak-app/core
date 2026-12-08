//go:build windows

package windows

// The background of the document regions on Windows (docs/spec/native-surfaces.md#document-regions-on-windows). A WebView2 with
// windowed hosting draws in a window of its own and has no native filter of that drawing, so the blur of a region is a still: the
// region captures its web view, blurs the capture, and shows it in a layered child window of its surface host directly above the
// window of its controller. Call every function on the UI thread, which owns the windows and the web views.

import (
	"bytes"
	"errors"
	"fmt"
	"image"
	"image/draw"
	"image/png"
	"math"
	"sync"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

const (
	// webviewCapturePreview is the slot of ICoreWebView2::CapturePreview, and capturePreviewPNG its format
	// COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG.
	webviewCapturePreview = 30
	capturePreviewPNG     = 0

	// The slots of IStream (objidl.h).
	streamRead = 3
	streamSeek = 5

	// STREAM_SEEK_SET.
	streamSeekSet = 0
)

// regionBlurDeviation is the standard deviation of the blur in CSS pixels, the radius of the CSS blur(3px) of the surface documents.
const regionBlurDeviation = 3

// The classes of the cover windows of the regions, both layered: the blurred still of the background and the diagnostic viewport
// marker.
const (
	regionBlurClass   = "soksak-region-blur"
	regionMarkerClass = "soksak-region-marker"
)

// regionCover is a child window of the surface host of a region that lies above the window of its controller at the bounds of the
// region: the blurred still of its background, or its diagnostic viewport marker. class is the class of its window, and fit gives the
// window its content for a size in pixels at each placement.
type regionCover struct {
	window uintptr
	class  string
	fit    func(window uintptr, width, height int32) error
}

// regionCoverProc is the window procedure of the cover windows: a cover passes the pointer to the region below it, as the filter
// and the border of the other systems take no input.
func regionCoverProc(window, message, wParam, lParam uintptr) uintptr {
	if message == wmNcHitTest {
		return htTransparent
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// registerRegionCoverClass registers the cover class name.
func registerRegionCoverClass(name string) error {
	className, err := sys.UTF16PtrFromString(name)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(regionCoverProc), className: className}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", name, err)
	}
	return nil
}

// cover creates a hidden layered cover window of the class name in the host of the region and places it.
func (r *documentRegion) cover(name string, fit func(window uintptr, width, height int32) error) (*regionCover, error) {
	className, err := sys.UTF16PtrFromString(name)
	if err != nil {
		return nil, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return nil, fmt.Errorf("module: %w", err)
	}
	window, _, err := procCreateWindowExW.Call(wsExLayered, uintptr(unsafe.Pointer(className)), 0, wsChild|wsClipSiblings, 0, 0, 0, 0,
		r.host, 0, instance, 0)
	if window == 0 {
		return nil, fmt.Errorf("the %s window in the host %#x: %w", name, r.host, err)
	}
	// default: GetWindowLongPtrW of a window that exists answers its extended style.
	if style, _, _ := procGetWindowLongPtrW.Call(window, gwlExStyle); style&wsExLayered == 0 {
		// default: the window that this function created is destroyed.
		procDestroyWindow.Call(window)
		return nil, fmt.Errorf("the system dropped WS_EX_LAYERED of the %s window; a layered child window needs the declaration of "+
			"Windows 8 or later in the manifest of the application", name)
	}
	cover := &regionCover{window: window, class: name, fit: fit}
	r.covers = append(r.covers, cover)
	if err := r.placeCover(cover); err != nil {
		r.uncover(cover)
		return nil, err
	}
	return cover, nil
}

// placeCover places cover at the bounds of the region above the window of its controller, gives it its content for their size, and
// shows it while the region shows with a pixel on each side.
func (r *documentRegion) placeCover(cover *regionCover) error {
	shown := r.frame.placed && r.frame.visible
	if r.frame.placed {
		bounds, err := regionBounds(r.host, r.frame)
		if err != nil {
			return err
		}
		width, height := bounds.right-bounds.left, bounds.bottom-bounds.top
		if placed, _, err := procSetWindowPos.Call(cover.window, hwndTop, uintptr(bounds.left), uintptr(bounds.top), uintptr(width),
			uintptr(height), swpNoActivate); placed == 0 {
			return fmt.Errorf("the place of the cover %#x: %w", cover.window, err)
		}
		shown = shown && width > 0 && height > 0
		if shown {
			if err := cover.fit(cover.window, width, height); err != nil {
				return err
			}
		}
	}
	command := uintptr(swHide)
	if shown {
		command = swShowNA
	}
	// default: ShowWindow answers whether the window was visible before, not a failure.
	procShowWindow.Call(cover.window, command)
	return nil
}

// placeCovers places each cover of the region after a placement of the region.
func (r *documentRegion) placeCovers() {
	for _, cover := range r.covers {
		if err := r.placeCover(cover); err != nil {
			reportRegion(err)
		}
	}
}

// coverOf returns the cover of the class name of the region, or nil.
func (r *documentRegion) coverOf(name string) *regionCover {
	for _, cover := range r.covers {
		if cover.class == name {
			return cover
		}
	}
	return nil
}

// uncover destroys cover and removes it from the covers of the region.
func (r *documentRegion) uncover(cover *regionCover) {
	for index, held := range r.covers {
		if held == cover {
			r.covers = append(r.covers[:index], r.covers[index+1:]...)
			break
		}
	}
	if destroyed, _, err := procDestroyWindow.Call(cover.window); destroyed == 0 {
		reportRegion(fmt.Errorf("the destruction of the cover %#x: %w", cover.window, err))
	}
}

// regionBlur is the blurred still of the background of a region: its pixels, top row first, in the format of a DIB section (B, G,
// R, A with premultiplied alpha), and the window that shows it.
type regionBlur struct {
	pixels        []uint32
	width, height int32
	cover         *regionCover
}

// SetDocumentBackground blurs the region while a dialog is open: a region that finished a load captures itself at once, and another
// at the end of its first load. The clear removes the blurred still.
func (implementation) SetDocumentBackground(document unsafe.Pointer, enabled bool) {
	region := documentRegionOf(document)
	if region == nil {
		reportRegion(errors.New("the background names no document region"))
		return
	}
	if region.background == enabled {
		return
	}
	region.background = enabled
	if !enabled {
		region.clearBlur()
		return
	}
	if region.core != 0 && region.loaded {
		region.captureBlur()
	}
}

// clearBlur removes the blurred still of the region and ends the capture that runs.
func (r *documentRegion) clearBlur() {
	// A capture that answers later finds another number and is dropped.
	r.captures++
	r.capturing = false
	if r.blur != nil {
		if r.blur.cover != nil {
			r.uncover(r.blur.cover)
		}
		r.blur = nil
	}
}

// loadEnded captures the blurred still of a region whose background was set before it finished a load.
func (r *documentRegion) loadEnded() {
	r.loaded = true
	if r.background && r.blur == nil && !r.capturing {
		r.captureBlur()
	}
}

// captureBlur captures the web view of the region into a PNG image in a memory stream; the completion blurs it and shows it.
func (r *documentRegion) captureBlur() {
	r.captures++
	number := r.captures
	// default: SHCreateMemStream returns a null stream at a failure and sets no error.
	stream, _, _ := procSHCreateMemStream.Call(0, 0)
	if stream == 0 {
		reportRegion(errors.New("the capture of the background: SHCreateMemStream returned no stream"))
		return
	}
	r.capturing = true
	handler := newHandler(handlerVtables().plain, func(result, _ uintptr) {
		defer comCall(stream, slotRelease)
		if r.closed || number != r.captures {
			return
		}
		r.capturing = false
		if failedResult(result) {
			reportRegion(resultError("the capture of the background: CapturePreview", result))
			return
		}
		if err := r.showBlur(stream); err != nil {
			reportRegion(fmt.Errorf("the capture of the background: %w", err))
		}
	})
	defer comCall(handler, slotRelease)
	if result := comCall(r.core, webviewCapturePreview, capturePreviewPNG, stream, handler); failedResult(result) {
		r.capturing = false
		comCall(stream, slotRelease)
		reportRegion(resultError("the capture of the background: CapturePreview", result))
	}
}

// showBlur reads the PNG image of stream, blurs it with the deviation of the background in the pixels of the region, and shows it in a
// layered cover window of the region.
func (r *documentRegion) showBlur(stream uintptr) error {
	data, err := readStream(stream)
	if err != nil {
		return err
	}
	picture, err := png.Decode(bytes.NewReader(data))
	if err != nil {
		return fmt.Errorf("the PNG image of CapturePreview: %w", err)
	}
	bounds := picture.Bounds()
	if bounds.Empty() {
		return errors.New("the PNG image of CapturePreview has no pixel")
	}
	premultiplied := image.NewRGBA(image.Rect(0, 0, bounds.Dx(), bounds.Dy()))
	draw.Draw(premultiplied, premultiplied.Bounds(), picture, bounds.Min, draw.Src)
	// default: GetDpiForWindow answers 0 for a handle that names no window and sets no error that GetLastError reads.
	dpi, _, _ := procGetDpiForWindow.Call(r.host)
	if dpi == 0 {
		return fmt.Errorf("the surface host %#x has no DPI", r.host)
	}
	blurRGBA(premultiplied.Pix, bounds.Dx(), bounds.Dy(), premultiplied.Stride, regionBlurDeviation*r.zoom*float64(dpi)/96)
	blur := &regionBlur{pixels: make([]uint32, bounds.Dx()*bounds.Dy()), width: int32(bounds.Dx()), height: int32(bounds.Dy())}
	for y := range bounds.Dy() {
		for x := range bounds.Dx() {
			at := premultiplied.Pix[y*premultiplied.Stride+x*4:]
			blur.pixels[y*bounds.Dx()+x] = uint32(at[3])<<24 | uint32(at[0])<<16 | uint32(at[1])<<8 | uint32(at[2])
		}
	}
	if err := registerRegionBlurClass(); err != nil {
		return err
	}
	r.blur = blur
	cover, err := r.cover(regionBlurClass, blur.paint)
	if err != nil {
		r.blur = nil
		return err
	}
	blur.cover = cover
	return nil
}

// registerRegionBlurClass registers the class of the blurred stills once.
var registerRegionBlurClass = sync.OnceValue(func() error { return registerRegionCoverClass(regionBlurClass) })

// paint gives the layered window the still stretched to width × height pixels, the bounds of the region at this placement.
func (b *regionBlur) paint(window uintptr, width, height int32) error {
	section, err := newDIBSection(width, height)
	if err != nil {
		return fmt.Errorf("the blurred still: %w", err)
	}
	defer section.free()
	pixels := b.pixels
	if width != b.width || height != b.height {
		// The still holds the region as it was when the background was set, so a new size stretches it.
		pixels = make([]uint32, int(width)*int(height))
		for y := range height {
			from := int(y) * int(b.height) / int(height) * int(b.width)
			for x := range width {
				pixels[int(y)*int(width)+int(x)] = b.pixels[from+int(x)*int(b.width)/int(width)]
			}
		}
	}
	section.setPixels(pixels)
	if err := paintLayered(window, section); err != nil {
		return fmt.Errorf("the blurred still: %w", err)
	}
	return nil
}

// paintLayered gives the layered window the pixels of section, which has the size of the window.
func paintLayered(window uintptr, section dibSection) error {
	screen, _, err := procGetDC.Call(0)
	if screen == 0 {
		return fmt.Errorf("the screen of %#x: %w", window, err)
	}
	// default: ReleaseDC of the context of the screen that GetDC gave answers whether it was released, which nothing else needs.
	defer procReleaseDC.Call(0, screen)
	size := [2]int32{section.width, section.height}
	origin := [2]int32{}
	// BLENDFUNCTION: AC_SRC_OVER, no flags, the constant alpha 255 and AC_SRC_ALPHA, the per-pixel alpha of premultiplied pixels.
	blend := uint32(255<<16 | 1<<24)
	if updated, _, err := procUpdateLayeredWindow.Call(window, screen, 0, uintptr(unsafe.Pointer(&size)), section.context,
		uintptr(unsafe.Pointer(&origin)), 0, uintptr(unsafe.Pointer(&blend)), ulwAlpha); updated == 0 {
		return fmt.Errorf("UpdateLayeredWindow %#x: %w", window, err)
	}
	return nil
}

// readStream reads stream from its start to its end.
func readStream(stream uintptr) ([]byte, error) {
	if result := comCall(stream, streamSeek, 0, streamSeekSet, 0); failedResult(result) {
		return nil, resultError("IStream::Seek", result)
	}
	var data []byte
	buffer := make([]byte, 1<<16)
	for {
		var read uint32
		result := comCall(stream, streamRead, uintptr(unsafe.Pointer(&buffer[0])), uintptr(len(buffer)), uintptr(unsafe.Pointer(&read)))
		if failedResult(result) {
			return nil, resultError("IStream::Read", result)
		}
		data = append(data, buffer[:read]...)
		if read == 0 {
			return data, nil
		}
	}
}

// blurRGBA blurs the premultiplied RGBA pixels of an image of width × height with stride bytes per row by the Gaussian blur of
// deviation pixels: three box blurs of the width that W3C Filter Effects gives for it, as the blur of the regions on Linux.
func blurRGBA(pixels []uint8, width, height, stride int, deviation float64) {
	box := int(math.Floor(deviation*3*math.Sqrt(2*math.Pi)/4 + 0.5))
	if box < 1 || width < 1 || height < 1 {
		return
	}
	line := make([]uint8, max(width, height)*4)
	for range 3 {
		boxBlur(pixels, height, width, 4, stride, box, line)
		boxBlur(pixels, width, height, stride, 4, box, line)
	}
}

// boxBlur blurs the rows of the pixels (or the columns, with step and stride exchanged): each output pixel is the mean of the box of
// width pixels around it, and the box stops at the edges of the image.
func boxBlur(pixels []uint8, lines, length, step, stride, width int, line []uint8) {
	before := width / 2
	after := width - before - 1
	for index := range lines {
		start := index * stride
		for at := range length {
			copy(line[at*4:at*4+4], pixels[start+at*step:start+at*step+4])
		}
		for channel := range 4 {
			sum, count := 0, 0
			for at := 0; at <= after && at < length; at++ {
				sum += int(line[at*4+channel])
				count++
			}
			for at := range length {
				pixels[start+at*step+channel] = uint8((sum + count/2) / count)
				if enter := at + after + 1; enter < length {
					sum += int(line[enter*4+channel])
					count++
				}
				if leave := at - before; leave >= 0 {
					sum -= int(line[leave*4+channel])
					count--
				}
			}
		}
	}
}
