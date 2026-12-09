//go:build windows

package windows

// The diagnostic viewport marker of the document regions (docs/spec/native-surfaces.md#document-regions-on-windows): a layered child
// window of the document window, transparent to the pointer, above every other child of it and over its client area, which paints a
// cyan border of 2 points inside that area and leaves its inside to its color key. Only the diagnostic command calls it.

import (
	"errors"
	"fmt"
	"math"
	"sync"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

const (
	// documentMarkerClass is the class of the marker windows.
	documentMarkerClass = "soksak-document-marker"
	// documentMarkerWidth is the width of the border in points.
	documentMarkerWidth = 2.0
	// documentMarkerKey is the color key of the inside, which the window does not draw (magenta, a COLORREF of 0x00BBGGRR).
	documentMarkerKey = 0x00FF00FF

	wsExNoActivate = 0x08000000
	lwaColorKey    = 0x1
)

// documentMarkerColor is the color of the border.
var documentMarkerColor = [3]uint8{0, 255, 255}

var (
	procCreateSolidBrush = gdi32.NewProc("CreateSolidBrush")
	procFillRect         = user32.NewProc("FillRect")
)

var registerDocumentMarkerClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(documentMarkerClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(documentMarkerProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", documentMarkerClass, err)
	}
	return nil
})

// fillArea fills area of context with color.
func fillArea(context uintptr, area *rect, color uintptr) {
	brush, _, _ := procCreateSolidBrush.Call(color)
	if brush == 0 {
		return
	}
	// default: FillRect answers 0 for a failure, which leaves the area unpainted; a window procedure has no caller to tell.
	procFillRect.Call(context, uintptr(unsafe.Pointer(area)), brush)
	procDeleteObject.Call(brush)
}

// documentMarkerProc is the window procedure of a marker window: it passes the pointer on, and paints its inside with the color key and
// its border cyan.
func documentMarkerProc(window, message, wParam, lParam uintptr) uintptr {
	switch message {
	case wmNcHitTest:
		return htTransparent
	case wmEraseBkgnd:
		return 1
	case wmPaint:
		var paint [128]byte // PAINTSTRUCT, which is smaller
		// default: BeginPaint answers 0 when the window has nothing to paint; EndPaint below always ends what it began.
		context, _, _ := procBeginPaint.Call(window, uintptr(unsafe.Pointer(&paint[0])))
		var client rect
		if read, _, _ := procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client))); context != 0 && read != 0 {
			dpi, _, _ := procGetDpiForWindow.Call(window)
			width := int32(max(1, math.Round(documentMarkerWidth*float64(dpi)/96)))
			color := documentMarkerColor
			fillArea(context, &client, uintptr(color[0])|uintptr(color[1])<<8|uintptr(color[2])<<16)
			inside := rect{left: client.left + width, top: client.top + width, right: client.right - width, bottom: client.bottom - width}
			if inside.right > inside.left && inside.bottom > inside.top {
				fillArea(context, &inside, documentMarkerKey)
			}
		}
		procEndPaint.Call(window, uintptr(unsafe.Pointer(&paint[0])))
		return 0
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// documentMarkerWindow returns the marker window of the document window document, or 0 when it has none.
func documentMarkerWindow(document uintptr) uintptr {
	name, err := sys.UTF16PtrFromString(documentMarkerClass)
	if err != nil {
		return 0
	}
	// default: FindWindowExW answers 0 for no such child, which is the answer.
	marker, _, _ := procFindWindowExW.Call(document, 0, uintptr(unsafe.Pointer(name)), 0)
	return marker
}

// raiseDocumentMarker places the marker of the document window document, when it has one, above every other child of it over its
// client area, shown, and paints it again.
func raiseDocumentMarker(document uintptr) error {
	marker := documentMarkerWindow(document)
	if marker == 0 {
		return nil
	}
	var client rect
	if read, _, err := procGetClientRect.Call(document, uintptr(unsafe.Pointer(&client))); read == 0 {
		return fmt.Errorf("document marker area: %w", err)
	}
	if placed, _, err := procSetWindowPos.Call(marker, hwndTop, 0, 0, uintptr(client.right), uintptr(client.bottom),
		swpNoActivate|swpShowWindow); placed == 0 {
		return fmt.Errorf("document marker placement: %w", err)
	}
	// default: InvalidateRect of a window of this thread fails only for a destroyed window, which SetWindowPos above refused.
	procInvalidateRect.Call(marker, 0, 0)
	return nil
}

// markDocument starts or stops the marker of document; a stop without a region does nothing, and a start without a region and a
// closed region are refused with the texts of Linux.
func markDocument(document unsafe.Pointer, enabled bool) error {
	if document == nil {
		if enabled {
			return errors.New("the document view is required to enable the viewport marker")
		}
		return nil
	}
	window := pointerWindow(document)
	if _, err := regionOf(window, "the viewport marker"); err != nil {
		return errors.New("the document view is closed")
	}
	existing := documentMarkerWindow(window)
	if !enabled {
		if existing != 0 {
			if destroyed, _, err := procDestroyWindow.Call(existing); destroyed == 0 {
				return fmt.Errorf("the marker window was not destroyed: %w", err)
			}
		}
		return nil
	}
	if existing == 0 {
		if err := registerDocumentMarkerClass(); err != nil {
			return fmt.Errorf("the marker class was not registered: %w", err)
		}
		name, err := sys.UTF16PtrFromString(documentMarkerClass)
		if err != nil {
			return err
		}
		instance, _, err := procGetModuleHandleW.Call(0)
		if instance == 0 {
			return fmt.Errorf("the module of the marker has no handle: %w", err)
		}
		marker, _, err := procCreateWindowExW.Call(wsExLayered|wsExTransparent|wsExNoActivate, uintptr(unsafe.Pointer(name)), 0,
			wsChild|wsClipSiblings, 0, 0, 0, 0, window, 0, instance, 0)
		if marker == 0 {
			return fmt.Errorf("the marker window was not created: %w", err)
		}
		if done, _, _ := procSetLayeredWindowAttributes.Call(marker, documentMarkerKey, 255, lwaColorKey); done == 0 {
			procDestroyWindow.Call(marker)
			return errors.New("the marker takes no color key: a layered child window needs the declaration of Windows 8 or later in the manifest")
		}
	}
	if err := raiseDocumentMarker(window); err != nil {
		return fmt.Errorf("the marker window was not placed: %w", err)
	}
	return nil
}

// SetDocumentViewportMarker starts or stops the viewport marker of document and answers its color and width
// (docs/spec/native-surfaces.md#document-regions-on-windows). Call it on the UI thread.
func (implementation) SetDocumentViewportMarker(document unsafe.Pointer, enabled bool) ([3]uint8, float64, error) {
	if err := markDocument(document, enabled); err != nil {
		return [3]uint8{}, 0, fmt.Errorf("document viewport marker failed: %w", err)
	}
	return documentMarkerColor, documentMarkerWidth, nil
}
