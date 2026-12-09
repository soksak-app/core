//go:build windows

package windows

// The background of the document regions (docs/spec/native-surfaces.md#document-regions-on-windows): WebView2 with windowed hosting
// has no filter of its content, so while a dialog is open a region shows a blurred still of its content in an opaque child window of
// its document window, above its web view, which is hidden while the still shows (webViewShown says why). The still is a PNG of CapturePreview, blurred with three box blurs of the width that W3C
// Filter Effects gives for a Gaussian blur of 3 CSS pixels times the zoom times the DPI scale, as Linux blurs its regions
// (packages/native/src/platform/linux/document_blur.c). Call these functions on the UI thread.

import (
	"bytes"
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

// documentBlurClass is the class of the window that shows the still of a region.
const documentBlurClass = "soksak-document-blur"

const (
	// ICoreWebView2.CapturePreview (WebView2.h) and COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG.
	webviewCapturePreview = 30
	capturePreviewPNG     = 0

	// IStream.Stat (objidl.h: IUnknown 3, ISequentialStream Read and Write, then Seek, SetSize, CopyTo, Commit, Revert, LockRegion,
	// UnlockRegion, Stat) and STATFLAG_NONAME.
	streamStat     = 12
	statFlagNoName = 1

	wmPaint      = 0x000F
	wmEraseBkgnd = 0x0014
	dibRGBColors = 0
	srcCopy      = 0x00CC0020
)

var (
	procCreateStreamOnHGlobal = ole32.NewProc("CreateStreamOnHGlobal")
	procGetHGlobalFromStream  = ole32.NewProc("GetHGlobalFromStream")
	procBeginPaint            = user32.NewProc("BeginPaint")
	procEndPaint              = user32.NewProc("EndPaint")
	procInvalidateRect        = user32.NewProc("InvalidateRect")
	procStretchDIBits         = gdi32.NewProc("StretchDIBits")
)

// documentStill is a still of a region: premultiplied BGRA rows of width pixels, top row first.
type documentStill struct {
	width, height int
	pixels        []byte
}

// documentBlurs are the stills that the blur windows show, by blur window.
var documentBlurs = struct {
	sync.Mutex
	of map[uintptr]documentStill
}{of: map[uintptr]documentStill{}}

// blurDeviation is the standard deviation in device pixels of the blur of a region: 3 CSS pixels times its zoom (0 for none, which is
// 1) times the scale of dpi.
// procGlobalLock and procGlobalUnlock lock and unlock the memory of the still that CapturePreview gives.
var (
	procGlobalLock   = kernel32.NewProc("GlobalLock")
	procGlobalUnlock = kernel32.NewProc("GlobalUnlock")
)

func blurDeviation(zoom float64, dpi uint32) float64 {
	if zoom == 0 {
		zoom = 1
	}
	return 3 * zoom * float64(dpi) / 96
}

// blurBoxWidth is the width of each of the three box blurs that W3C Filter Effects gives for a Gaussian blur of deviation, 0 for none.
func blurBoxWidth(deviation float64) int {
	return int(math.Floor(deviation*3*math.Sqrt(2*math.Pi)/4 + 0.5))
}

// boxBlur blurs lines of length pixels each: the pixel at of a line is at start + at*step, and line index starts at index*stride. Each
// output pixel is the mean of the box of width pixels around it, which stops at the edges of the image.
func boxBlur(pixels []byte, lines, length, step, stride, width int, line []byte) {
	before, after := width/2, width-width/2-1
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
				pixels[start+at*step+channel] = byte((sum + count/2) / count)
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

// blurPixels blurs the BGRA pixels of an image of width × height with three box blurs of the rows and the columns for deviation.
func blurPixels(pixels []byte, width, height int, deviation float64) {
	box := blurBoxWidth(deviation)
	if box < 1 || width < 1 || height < 1 {
		return
	}
	line := make([]byte, max(width, height)*4)
	for range 3 {
		boxBlur(pixels, height, width, 4, width*4, box, line)
		boxBlur(pixels, width, height, width*4, 4, box, line)
	}
}

// stillOfPNG decodes encoded into a still of premultiplied BGRA rows.
func stillOfPNG(encoded []byte) (documentStill, error) {
	picture, err := png.Decode(bytes.NewReader(encoded))
	if err != nil {
		return documentStill{}, fmt.Errorf("document still: %w", err)
	}
	bounds := picture.Bounds()
	premultiplied := image.NewRGBA(image.Rect(0, 0, bounds.Dx(), bounds.Dy()))
	draw.Draw(premultiplied, premultiplied.Bounds(), picture, bounds.Min, draw.Src)
	pixels := premultiplied.Pix
	for at := 0; at < len(pixels); at += 4 {
		pixels[at], pixels[at+2] = pixels[at+2], pixels[at]
	}
	return documentStill{width: bounds.Dx(), height: bounds.Dy(), pixels: pixels}, nil
}

// registerDocumentBlurClass registers the class of the blur windows once.
var registerDocumentBlurClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(documentBlurClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(documentBlurProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", documentBlurClass, err)
	}
	return nil
})

// bitmapInfo is a BITMAPINFO with its one color entry, which a 32-bit BI_RGB image does not read.
type bitmapInfo struct {
	header bitmapInfoHeader
	colors [1]uint32
}

// documentBlurProc is the window procedure of a blur window: it paints its still stretched to its client area, erases nothing, since the
// still covers the whole area, and forgets its still with its window.
func documentBlurProc(window, message, wParam, lParam uintptr) uintptr {
	switch message {
	case wmEraseBkgnd:
		return 1
	case wmPaint:
		var paint [128]byte // PAINTSTRUCT, which is smaller
		// default: BeginPaint answers 0 when the window has nothing to paint; EndPaint below always ends what it began.
		context, _, _ := procBeginPaint.Call(window, uintptr(unsafe.Pointer(&paint[0])))
		if context != 0 {
			documentBlurs.Lock()
			still, found := documentBlurs.of[window]
			documentBlurs.Unlock()
			var client rect
			if read, _, _ := procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client))); found && read != 0 && len(still.pixels) > 0 {
				info := bitmapInfo{header: bitmapInfoHeader{size: uint32(unsafe.Sizeof(bitmapInfoHeader{})), width: int32(still.width),
					height: -int32(still.height), planes: 1, bitCount: 32}}
				// default: StretchDIBits answers the count of lines that it drew and 0 for a failure, which leaves the area unpainted
				// until the next still; a window procedure has no caller to tell.
				procStretchDIBits.Call(context, 0, 0, uintptr(client.right), uintptr(client.bottom), 0, 0, uintptr(still.width),
					uintptr(still.height), uintptr(unsafe.Pointer(&still.pixels[0])), uintptr(unsafe.Pointer(&info)), dibRGBColors, srcCopy)
			}
		}
		procEndPaint.Call(window, uintptr(unsafe.Pointer(&paint[0])))
		return 0
	case wmNcDestroy:
		documentBlurs.Lock()
		delete(documentBlurs.of, window)
		documentBlurs.Unlock()
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// documentBlurWindow returns the blur window of the document window document, or 0 when it shows none.
func documentBlurWindow(document uintptr) uintptr {
	name, err := sys.UTF16PtrFromString(documentBlurClass)
	if err != nil {
		return 0
	}
	// default: FindWindowExW answers 0 for no such child, which is the answer.
	blur, _, _ := procFindWindowExW.Call(document, 0, uintptr(unsafe.Pointer(name)), 0)
	return blur
}

// showDocumentStill shows still in the blur window of document, which it creates above every other child of document and over its
// client area, and hides its web view; a region whose background is not enabled shows nothing.
func showDocumentStill(document uintptr, still documentStill) error {
	region, err := regionOf(document, "document background")
	if err != nil {
		return err
	}
	documentRegions.Lock()
	blurred := region.blurred
	documentRegions.Unlock()
	if !blurred {
		return nil
	}
	blur := documentBlurWindow(document)
	if blur == 0 {
		if err := registerDocumentBlurClass(); err != nil {
			return fmt.Errorf("document background: %w", err)
		}
		name, err := sys.UTF16PtrFromString(documentBlurClass)
		if err != nil {
			return err
		}
		instance, _, err := procGetModuleHandleW.Call(0)
		if instance == 0 {
			return fmt.Errorf("document background module: %w", err)
		}
		blur, _, err = procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(name)), 0, wsChild|wsClipSiblings, 0, 0, 0, 0, document, 0,
			instance, 0)
		if blur == 0 {
			return fmt.Errorf("document background window: %w", err)
		}
	}
	documentBlurs.Lock()
	documentBlurs.of[blur] = still
	documentBlurs.Unlock()
	if err := fitDocumentBlur(document, blur); err != nil {
		return err
	}
	documentRegions.Lock()
	region.stilled = true
	controller := region.controller
	documentRegions.Unlock()
	return showWebView(document, region, controller)
}

// fitDocumentBlur places blur above every other child of document over its client area, shown, and paints it again.
func fitDocumentBlur(document, blur uintptr) error {
	var client rect
	if read, _, err := procGetClientRect.Call(document, uintptr(unsafe.Pointer(&client))); read == 0 {
		return fmt.Errorf("document background area: %w", err)
	}
	if placed, _, err := procSetWindowPos.Call(blur, hwndTop, 0, 0, uintptr(client.right), uintptr(client.bottom),
		swpNoActivate|swpShowWindow); placed == 0 {
		return fmt.Errorf("document background placement: %w", err)
	}
	// default: InvalidateRect of a window of this thread with no rectangle fails only for a destroyed window, which SetWindowPos
	// above refused.
	procInvalidateRect.Call(blur, 0, 0)
	// The marker of a diagnostic build stays above the still.
	return raiseDocumentMarker(document)
}

// streamBytes returns the bytes written to stream, an IStream on a global memory object.
func streamBytes(stream uintptr) ([]byte, error) {
	var stat struct {
		name uintptr
		kind uint32
		size uint64
		rest [64]byte
	}
	if result := comCall(stream, streamStat, uintptr(unsafe.Pointer(&stat)), statFlagNoName); failedResult(result) {
		return nil, resultError("document still size", result)
	}
	var global uintptr
	if result, _, _ := procGetHGlobalFromStream.Call(stream, uintptr(unsafe.Pointer(&global))); failedResult(result) {
		return nil, resultError("document still memory", result)
	}
	address, _, err := procGlobalLock.Call(global)
	if address == 0 {
		return nil, fmt.Errorf("document still memory: %w", err)
	}
	// default: GlobalUnlock answers 0 with NO_ERROR for the last unlock, which is not a failure.
	defer procGlobalUnlock.Call(global)
	encoded := make([]byte, stat.size)
	if len(encoded) > 0 {
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&encoded[0])), address, uintptr(len(encoded)))
	}
	return encoded, nil
}

// captureDocument takes a new still of document when its background is enabled, its controller arrived and no still covers it yet: the
// web view under a still is hidden and renders nothing to capture, so a still stays until the disabling and is stretched to a new size.
// A still that arrives after a later capture, or after the disabling, is dropped.
func captureDocument(document uintptr, region *documentRegion) error {
	documentRegions.Lock()
	if !region.blurred || region.stilled || region.controller == 0 {
		documentRegions.Unlock()
		return nil
	}
	region.capture++
	capture, zoom := region.capture, region.zoom
	documentRegions.Unlock()
	core, err := documentCore(region)
	if err != nil || core == 0 {
		return err
	}
	defer comCall(core, slotRelease)
	var stream uintptr
	if result, _, _ := procCreateStreamOnHGlobal.Call(0, 1, uintptr(unsafe.Pointer(&stream))); failedResult(result) || stream == 0 {
		return resultError("document still stream", result)
	}
	handler := newHandler(handlerVtables().plain, func(result, _ uintptr) {
		defer comCall(stream, slotRelease)
		documentRegions.Lock()
		current := region.blurred && region.capture == capture
		documentRegions.Unlock()
		if !current {
			return
		}
		if failedResult(result) {
			reportDocument(resultError("document still", result))
			return
		}
		encoded, err := streamBytes(stream)
		var still documentStill
		if err == nil {
			still, err = stillOfPNG(encoded)
		}
		if err != nil {
			reportDocument(err)
			return
		}
		// default: GetDpiForWindow answers 0 for a destroyed window, whose region regionOf refuses below.
		dpi, _, _ := procGetDpiForWindow.Call(document)
		blurPixels(still.pixels, still.width, still.height, blurDeviation(zoom, uint32(dpi)))
		if err := showDocumentStill(document, still); err != nil {
			reportDocument(err)
		}
	})
	defer comCall(handler, slotRelease)
	if result := comCall(core, webviewCapturePreview, capturePreviewPNG, stream, handler); failedResult(result) {
		comCall(stream, slotRelease)
		return resultError("document still", result)
	}
	return nil
}

// setDocumentBackground enables or disables the background of document: enabling takes a still, disabling shows the web view again,
// destroys the blur window and drops a still that is still on its way.
func setDocumentBackground(document unsafe.Pointer, enabled bool) error {
	window := pointerWindow(document)
	region, err := regionOf(window, "document background")
	if err != nil {
		return err
	}
	documentRegions.Lock()
	region.blurred = enabled
	region.capture++
	stilled := region.stilled
	if !enabled {
		region.stilled = false
	}
	controller := region.controller
	documentRegions.Unlock()
	if enabled {
		return captureDocument(window, region)
	}
	if stilled {
		if err := showWebView(window, region, controller); err != nil {
			return err
		}
	}
	if blur := documentBlurWindow(window); blur != 0 {
		if destroyed, _, err := procDestroyWindow.Call(blur); destroyed == 0 {
			return fmt.Errorf("document background removal: %w", err)
		}
	}
	return nil
}

// SetDocumentBackground blurs document while a dialog is open; a refusal writes its reason to standard error.
func (implementation) SetDocumentBackground(document unsafe.Pointer, enabled bool) {
	if err := setDocumentBackground(document, enabled); err != nil {
		reportDocument(err)
	}
}

// refreshDocumentStill fits the blur window of document to its new size, which stretches its still, and takes a still of the new size
// when none arrived yet.
func refreshDocumentStill(document uintptr, region *documentRegion) error {
	if blur := documentBlurWindow(document); blur != 0 {
		if err := fitDocumentBlur(document, blur); err != nil {
			return err
		}
	}
	return captureDocument(document, region)
}
