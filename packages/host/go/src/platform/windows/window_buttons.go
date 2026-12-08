//go:build windows

package windows

// The window buttons of a window whose title bar the page sets on Windows (docs/spec/hosts.md#window-buttons). The page draws the
// first row of the window, and the platform draws minimize, maximize or restore, and close over its right end, as the mygo fork draws
// the buttons of a window with a hidden title bar: the caption buttons of the system keep the caption height of the system and lie
// under the drawing of the window, so they cannot fill a first row of another height or take the scheme of the page. The buttons are
// a layered child window of the class windowButtonsClass above the windows of the web views, as tall as the title bar and one button
// width of 46 DIPs per button, whose pixels carry their alpha (UpdateLayeredWindow), so the page shows around the glyphs. Its hit test
// answers HTMINBUTTON, HTMAXBUTTON and HTCLOSE, so the default window procedure of the non-client move over the maximize button opens
// the Snap layouts of Windows 11, and the release of the left button over the pressed button sends the window its system command.
//
// Each button is also a child window of the class BUTTON of the window of the buttons, at the place of the button, named by its
// command, so UI Automation reads a button element with that name and the Invoke pattern, as it reads the caption buttons of the
// system. A layered window that takes its pixels from UpdateLayeredWindow shows no child window, so the BUTTON windows draw nothing;
// their hit test answers HTTRANSPARENT, so the pointer reaches the window of the buttons; and the click that Invoke sends (BM_CLICK)
// sends the window the system command of the button without the focus that a click of a BUTTON takes.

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

var (
	procGetDC               = user32.NewProc("GetDC")
	procReleaseDC           = user32.NewProc("ReleaseDC")
	procUpdateLayeredWindow = user32.NewProc("UpdateLayeredWindow")
	procTrackMouseEvent     = user32.NewProc("TrackMouseEvent")
	procDrawTextW           = user32.NewProc("DrawTextW")
	procCreateFontW         = gdi32.NewProc("CreateFontW")
	procGetTextFaceW        = gdi32.NewProc("GetTextFaceW")
	procSetBkMode           = gdi32.NewProc("SetBkMode")
	procSetTextColor        = gdi32.NewProc("SetTextColor")
	procGdiFlush            = gdi32.NewProc("GdiFlush")
	procCreateCompatibleDC  = gdi32.NewProc("CreateCompatibleDC")
	procCreateDIBSection    = gdi32.NewProc("CreateDIBSection")
	procSelectObject        = gdi32.NewProc("SelectObject")
	procDeleteDC            = gdi32.NewProc("DeleteDC")
	procSendCommand         = user32.NewProc("SendMessageW")
	procSetWindowTextW      = user32.NewProc("SetWindowTextW")
	procEnableWindow        = user32.NewProc("EnableWindow")
	procIsWindowEnabled     = user32.NewProc("IsWindowEnabled")
	procGetDlgCtrlID        = user32.NewProc("GetDlgCtrlID")
	procElementTextW        = user32.NewProc("GetWindowTextW")
)

// windowButtonsClass is the class of the windows of the window buttons.
const windowButtonsClass = "soksak-window-buttons"

// The measures of the window buttons in DIPs: a button of Windows is 46 wide and holds a glyph of 10.
const (
	buttonWidth = 46
	glyphSize   = 10
)

// The values of the window buttons (winuser.h, wingdi.h).
const (
	htMinButton       = 8
	htMaxButton       = 9
	htClose           = 20
	wmNcMouseMove     = 0x00A0
	wmNcLButtonDown   = 0x00A1
	wmNcLButtonUp     = 0x00A2
	wmNcLButtonDblClk = 0x00A3
	wmNcRButtonDown   = 0x00A4
	wmNcRButtonUp     = 0x00A5
	wmNcRButtonDblClk = 0x00A6
	wmNcMouseLeave    = 0x02A2
	wmMouseLeave      = 0x02A3
	wmSysCommand      = 0x0112
	scMinimize        = 0xF020
	scMaximize        = 0xF030
	scClose           = 0xF060
	scRestore         = 0xF120
	tmeLeave          = 0x00000002
	tmeNonClient      = 0x00000010
	wsMinimizeBox     = 0x00020000
	wsMaximizeBox     = 0x00010000
	ulwAlpha          = 0x2
	dtCenter          = 0x1
	dtVCenter         = 0x4
	dtSingleLine      = 0x20
	dtNoPrefix        = 0x800
	bkTransparent     = 1
	bmClick           = 0x00F5
	bnClicked         = 0
	bsPushButton      = 0
	wsButtonVisible   = 0x10000000
	wsExNoParentNote  = 0x00000004
	// elementSubclass is the id of the subclass of the BUTTON windows of the window buttons.
	elementSubclass = 0x736f6b62
)

// windowButton is one of the window buttons.
type windowButton int

const (
	minimizeButton windowButton = iota
	maximizeButton
	closeButton
)

// glyph is the glyph of the button in Segoe Fluent Icons and Segoe MDL2 Assets, which hold them at the same code points.
func (b windowButton) glyph(maximized bool) uint16 {
	switch b {
	case minimizeButton:
		return 0xE921 // ChromeMinimize
	case maximizeButton:
		if maximized {
			return 0xE923 // ChromeRestore
		}
		return 0xE922 // ChromeMaximize
	}
	return 0xE8BB // ChromeClose
}

// hitTest is the answer of the hit test over the button.
func (b windowButton) hitTest() uintptr {
	switch b {
	case minimizeButton:
		return htMinButton
	case maximizeButton:
		return htMaxButton
	}
	return htClose
}

// name is the name of the button, the name of its command.
func (b windowButton) name(maximized bool) string {
	switch b {
	case minimizeButton:
		return "Minimize"
	case maximizeButton:
		if maximized {
			return "Restore"
		}
		return "Maximize"
	}
	return "Close"
}

// command is the system command that a click of the button sends the window.
func (b windowButton) command(maximized bool) uintptr {
	switch b {
	case minimizeButton:
		return scMinimize
	case maximizeButton:
		if maximized {
			return scRestore
		}
		return scMaximize
	}
	return scClose
}

// shownButtons are the buttons of window from the left to the right: close alone for a window that can be neither minimized nor
// maximized, as Windows shows it.
func shownButtons(window uintptr) []windowButton {
	if windowStyle(window)&(wsMinimizeBox|wsMaximizeBox) == 0 {
		return []windowButton{closeButton}
	}
	return []windowButton{minimizeButton, maximizeButton, closeButton}
}

// buttonEnabled reports whether window takes the command of the button.
func buttonEnabled(window uintptr, b windowButton) bool {
	switch b {
	case minimizeButton:
		return windowStyle(window)&wsMinimizeBox != 0
	case maximizeButton:
		return windowStyle(window)&wsMaximizeBox != 0
	}
	return true
}

// registerWindowButtonsClass registers the class of the windows of the window buttons once.
var registerWindowButtonsClass = sync.OnceValue(func() error {
	name, err := sys.UTF16PtrFromString(windowButtonsClass)
	if err != nil {
		return err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return fmt.Errorf("module: %w", err)
	}
	class := windowClass{instance: instance, proc: syscall.NewCallback(windowButtonsProc), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return fmt.Errorf("class %s: %w", windowButtonsClass, err)
	}
	return nil
})

// createWindowButtons creates the window of the buttons of window, hidden, as a layered child window of window. The desktop window
// manager shows the pixels of a layered child window over a window without a redirection bitmap as over a window with one
// (docs/spec/hosts.md#window-buttons).
func createWindowButtons(window uintptr) (uintptr, error) {
	if err := registerWindowButtonsClass(); err != nil {
		return 0, fmt.Errorf("window buttons: %w", err)
	}
	class, err := sys.UTF16PtrFromString(windowButtonsClass)
	if err != nil {
		return 0, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return 0, fmt.Errorf("window buttons module: %w", err)
	}
	buttons, _, err := procCreateWindowExW.Call(wsExLayered, uintptr(unsafe.Pointer(class)), 0, wsChild|wsClipSiblings, 0, 0, 0, 0,
		window, 0, instance, 0)
	if buttons == 0 {
		// CreateWindowExW of a layered child window in a process whose manifest declares no Windows 8 or later fails without an error
		// code, which GetLastError then answers as 0.
		cause := err
		if errno, ok := err.(syscall.Errno); ok && errno == 0 {
			cause = errors.New("the system refused the window without an error code")
		}
		return 0, fmt.Errorf("the window buttons of window %#x: %w; a layered child window needs the declaration of Windows 8 or later "+
			"in the manifest of the application", window, cause)
	}
	// default: GetWindowLongPtrW of a window that exists answers its extended style.
	if style, _, _ := procGetWindowLongPtrW.Call(buttons, gwlExStyle); style&wsExLayered == 0 {
		// default: the window that this function created is destroyed, and nothing refers to it.
		procDestroyWindow.Call(buttons)
		return 0, fmt.Errorf("the window buttons of window %#x: the system dropped WS_EX_LAYERED", window)
	}
	return buttons, nil
}

// buttonsArea is the place of the window of the buttons of window in its client area, in pixels: the left edge, the width and the
// height, which is the title bar.
func buttonsArea(window uintptr) (left, width, height int32, err error) {
	var client rect
	if read, _, err := procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client))); read == 0 {
		return 0, 0, 0, fmt.Errorf("window %#x client area: %w", window, err)
	}
	scale, err := windowScale(window)
	if err != nil {
		return 0, 0, 0, err
	}
	height, err = titlebarPixels(window)
	if err != nil {
		return 0, 0, 0, err
	}
	width = int32(math.Round(buttonWidth*scale)) * int32(len(shownButtons(window)))
	return client.right - width, width, height, nil
}

// layoutButtons places the window of the buttons of window at the right end of its title bar above its other child windows and draws
// them, or hides them while the window shows in full screen. A minimized window has no client area to place them in, so it keeps
// them. Call it on the UI thread.
func layoutButtons(window uintptr) error {
	state := titlebarOf(window)
	if state == nil || state.buttons == 0 {
		return nil
	}
	// default: IsIconic sets no error that GetLastError reads, so its value is the whole answer.
	if minimized, _, _ := procIsIconic.Call(window); minimized != 0 {
		return nil
	}
	full, err := fullScreen(window)
	if err != nil {
		return err
	}
	if full {
		if hidden, _, err := procSetWindowPos.Call(state.buttons, 0, 0, 0, 0, 0,
			swpNoMove|swpNoSize|swpNoZOrder|swpNoActivate|swpHideWindow); hidden == 0 {
			return fmt.Errorf("window buttons of window %#x hide: %w", window, err)
		}
		return nil
	}
	left, width, height, err := buttonsArea(window)
	if err != nil {
		return err
	}
	if err := placeElements(window, state.buttons, width, height); err != nil {
		return err
	}
	// HWND_TOP places the buttons above the windows of the web views, which the framework creates before and after them.
	if placed, _, err := procSetWindowPos.Call(state.buttons, hwndTop, uintptr(left), 0, uintptr(width), uintptr(height),
		swpNoActivate|swpShowWindow); placed == 0 {
		return fmt.Errorf("window buttons of window %#x place: %w", window, err)
	}
	return paintButtons(window)
}

// rgba is a colour with straight alpha.
type rgba struct{ r, g, b, a uint8 }

// The close button of Windows 11 is red under the pointer, and that of Windows 10 a brighter red.
var (
	closeRed11 = rgba{0xC4, 0x2B, 0x1C, 0xFF}
	closeRed10 = rgba{0xE8, 0x11, 0x23, 0xFF}
)

// buttonColors are the backplate and the glyph colours of a button, after those of Windows: the glyph in the text colour of the scheme,
// fainter in an inactive window and for a disabled button; under the pointer a backplate of the glyph colour at 10 % and pressed at
// 20 %, or red behind a white glyph for close. At rest the backplate has the alpha 1, so the window of the buttons takes the pointer
// over each pixel of the buttons.
func buttonColors(b windowButton, enabled, dark, fluent, active, hot, pressed bool) (back, fore rgba) {
	fore = rgba{0, 0, 0, 0xE4}
	if dark {
		fore = rgba{0xFF, 0xFF, 0xFF, 0xFF}
	}
	back = rgba{0, 0, 0, 1}
	red := closeRed10
	if fluent {
		red = closeRed11
	}
	white := rgba{0xFF, 0xFF, 0xFF, 0xFF}
	switch {
	case !enabled:
		fore.a = 0x5C
	case pressed && b == closeButton:
		back, fore = rgba{red.r, red.g, red.b, 0xCC}, white
	case hot && b == closeButton:
		back, fore = red, white
	case pressed:
		back = rgba{fore.r, fore.g, fore.b, 0x33}
	case hot:
		back = rgba{fore.r, fore.g, fore.b, 0x1A}
	case !active:
		fore.a = 0x72
	}
	return back, fore
}

// glyphOver lays the glyph colour at the coverage cov (0 through 255) over the backplate and returns the premultiplied B, G, R, A pixel that
// UpdateLayeredWindow takes.
func glyphOver(fore rgba, cov uint32, back rgba) uint32 {
	foreAlpha := uint32(fore.a) * cov / 255
	backAlpha := uint32(back.a) * (255 - foreAlpha) / 255
	channel := func(f, b uint8) uint32 { return (uint32(f)*foreAlpha + uint32(b)*backAlpha) / 255 }
	return (foreAlpha+backAlpha)<<24 | channel(fore.r, back.r)<<16 | channel(fore.g, back.g)<<8 | channel(fore.b, back.b)
}

// buttonFont is the font of the glyphs at one DPI.
type buttonFont struct {
	font uintptr
	// fluent is Segoe Fluent Icons of Windows 11; Windows 10 has Segoe MDL2 Assets.
	fluent bool
}

// buttonFonts holds the font of the glyphs of each DPI, which the windows of the process share for its life.
var buttonFonts = struct {
	sync.Mutex
	of map[uintptr]buttonFont
}{of: map[uintptr]buttonFont{}}

// glyphFont is the font of the glyphs at dpi.
func glyphFont(dpi uintptr) (buttonFont, error) {
	buttonFonts.Lock()
	defer buttonFonts.Unlock()
	if font, ok := buttonFonts.of[dpi]; ok {
		return font, nil
	}
	size := -int32(math.Round(glyphSize * float64(dpi) / 96)) // the em height
	font := buttonFont{fluent: true}
	var err error
	if font.font, err = namedFont(size, "Segoe Fluent Icons"); err != nil {
		if font.font, err = namedFont(size, "Segoe MDL2 Assets"); err != nil {
			return buttonFont{}, fmt.Errorf("window buttons: no font of the caption glyphs: %w", err)
		}
		font.fluent = false
	}
	buttonFonts.of[dpi] = font
	return font, nil
}

// namedFont creates the font face of the em height height, and fails when the system has no such face and would substitute another.
func namedFont(height int32, face string) (uintptr, error) {
	const (
		fwNormal           = 400
		defaultCharset     = 1
		antialiasedQuality = 4
	)
	name, err := sys.UTF16PtrFromString(face)
	if err != nil {
		return 0, err
	}
	font, _, err := procCreateFontW.Call(uintptr(height), 0, 0, 0, fwNormal, 0, 0, 0, defaultCharset, 0, 0, antialiasedQuality, 0,
		uintptr(unsafe.Pointer(name)))
	if font == 0 {
		return 0, fmt.Errorf("CreateFontW %s: %w", face, err)
	}
	context, _, err := procCreateCompatibleDC.Call(0)
	if context == 0 {
		// default: DeleteObject of a font that this function made frees it, and its result names only whether it was one.
		procDeleteObject.Call(font)
		return 0, fmt.Errorf("CreateCompatibleDC: %w", err)
	}
	// default: SelectObject of a font into a memory context answers the previous font, which is restored before the context goes.
	previous, _, _ := procSelectObject.Call(context, font)
	buffer := make([]uint16, 64)
	// default: GetTextFaceW answers the length of the name it wrote, 0 for none, which the comparison below refuses.
	procGetTextFaceW.Call(context, uintptr(len(buffer)), uintptr(unsafe.Pointer(&buffer[0])))
	// default: as above, and DeleteDC of a context that this function made frees it.
	procSelectObject.Call(context, previous)
	procDeleteDC.Call(context)
	if got := sys.UTF16ToString(buffer); !strings.EqualFold(got, face) {
		// default: as above.
		procDeleteObject.Call(font)
		return 0, fmt.Errorf("the system has no font %s and gives %q", face, got)
	}
	return font, nil
}

// bitmapInfoHeader is a BITMAPINFOHEADER.
type bitmapInfoHeader struct {
	size                    uint32
	width, height           int32
	planes, bitCount        uint16
	compression, imageSize  uint32
	xPerMeter, yPerMeter    int32
	colorsUsed, colorsKnown uint32
}

// dibSection is a top-down 32-bit DIB section selected into a memory device context.
type dibSection struct {
	context, bitmap, previous, bits uintptr
	width, height                   int32
}

// newDIBSection creates a DIB section of width × height pixels.
func newDIBSection(width, height int32) (dibSection, error) {
	context, _, err := procCreateCompatibleDC.Call(0)
	if context == 0 {
		return dibSection{}, fmt.Errorf("CreateCompatibleDC: %w", err)
	}
	// A negative height makes the rows run from the top down.
	header := bitmapInfoHeader{size: uint32(unsafe.Sizeof(bitmapInfoHeader{})), width: width, height: -height, planes: 1, bitCount: 32}
	section := dibSection{context: context, width: width, height: height}
	section.bitmap, _, err = procCreateDIBSection.Call(context, uintptr(unsafe.Pointer(&header)), 0,
		uintptr(unsafe.Pointer(&section.bits)), 0, 0)
	if section.bitmap == 0 || section.bits == 0 {
		// default: DeleteDC of a context that this function made frees it.
		procDeleteDC.Call(context)
		return dibSection{}, fmt.Errorf("CreateDIBSection: %w", err)
	}
	// SelectObject of the bitmap into the context answers the default bitmap of the context, which free selects again, or 0 when it
	// fails.
	section.previous, _, err = procSelectObject.Call(context, section.bitmap)
	if section.previous == 0 {
		// default: DeleteObject of the bitmap and DeleteDC of the context that this function made free them.
		procDeleteObject.Call(section.bitmap)
		procDeleteDC.Call(context)
		return dibSection{}, fmt.Errorf("SelectObject: %w", err)
	}
	return section, nil
}

// pixels copies the pixels of the section.
func (d dibSection) pixels() []uint32 {
	pixels := make([]uint32, int(d.width)*int(d.height))
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&pixels[0])), d.bits, uintptr(len(pixels)*4))
	return pixels
}

// setPixels copies pixels into the section, which holds as many.
func (d dibSection) setPixels(pixels []uint32) {
	// default: RtlMoveMemory returns nothing and sets no error.
	procRtlMoveMemory.Call(d.bits, uintptr(unsafe.Pointer(&pixels[0])), uintptr(len(pixels)*4))
}

// free frees the section and its context.
func (d dibSection) free() {
	// default: the bitmap is selected out before it is deleted, and DeleteDC and DeleteObject of what newDIBSection made free them.
	procSelectObject.Call(d.context, d.previous)
	procDeleteDC.Call(d.context)
	procDeleteObject.Call(d.bitmap)
}

// renderButtons draws the buttons of window for its state and its scheme: the premultiplied B, G, R, A pixels, top row first, of a
// picture width × height pixels.
func renderButtons(window uintptr) (pixels []uint32, width, height int32, err error) {
	state := titlebarOf(window)
	if state == nil {
		return nil, 0, 0, fmt.Errorf("the window %#x has no title bar of the page", window)
	}
	titlebars.Lock()
	drawn := *state
	titlebars.Unlock()
	buttons := shownButtons(window)
	scale, err := windowScale(window)
	if err != nil {
		return nil, 0, 0, err
	}
	_, width, height, err = buttonsArea(window)
	if err != nil {
		return nil, 0, 0, err
	}
	if width <= 0 || height <= 0 {
		return nil, 0, 0, fmt.Errorf("the window buttons of window %#x have no pixel (%d × %d)", window, width, height)
	}
	each := width / int32(len(buttons))
	font, err := glyphFont(uintptr(math.Round(scale * 96)))
	if err != nil {
		return nil, 0, 0, err
	}
	mask, err := newDIBSection(width, height)
	if err != nil {
		return nil, 0, 0, fmt.Errorf("window buttons: %w", err)
	}
	defer mask.free()
	mask.setPixels(make([]uint32, int(width)*int(height)))
	// The glyphs are drawn white on black, so a channel of a pixel is the coverage of the glyph.
	// default: SelectObject of a font into a memory context answers the previous font, which is restored after the drawing.
	previous, _, _ := procSelectObject.Call(mask.context, font.font)
	// default: SetBkMode and SetTextColor of a memory context answer the previous values and fail only for an invalid context.
	procSetBkMode.Call(mask.context, bkTransparent)
	procSetTextColor.Call(mask.context, 0xFFFFFF)
	// default: IsZoomed sets no error that GetLastError reads, so its value is the whole answer.
	zoomed, _, _ := procIsZoomed.Call(window)
	for index, button := range buttons {
		glyph := button.glyph(zoomed != 0)
		area := rect{int32(index) * each, 0, int32(index+1) * each, height}
		if drawn, _, err := procDrawTextW.Call(mask.context, uintptr(unsafe.Pointer(&glyph)), 1, uintptr(unsafe.Pointer(&area)),
			dtCenter|dtVCenter|dtSingleLine|dtNoPrefix); drawn == 0 {
			// default: as above.
			procSelectObject.Call(mask.context, previous)
			return nil, 0, 0, fmt.Errorf("window buttons glyph: %w", err)
		}
	}
	// default: as above; GdiFlush answers whether the batch of the thread ran, which the drawn text above already reported.
	procSelectObject.Call(mask.context, previous)
	procGdiFlush.Call()
	coverage := mask.pixels()
	pixels = make([]uint32, len(coverage))
	for index, button := range buttons {
		hot := index == drawn.hot && (drawn.pressed < 0 || drawn.pressed == index)
		back, fore := buttonColors(button, buttonEnabled(window, button), drawn.dark, font.fluent, drawn.active, hot,
			hot && index == drawn.pressed)
		for y := range height {
			row := y * width
			for x := int32(index) * each; x < int32(index+1)*each; x++ {
				pixels[row+x] = glyphOver(fore, coverage[row+x]&0xFF, back)
			}
		}
	}
	return pixels, width, height, nil
}

// paintButtons gives the window of the buttons of window the pixels of its buttons. Call it on the UI thread.
func paintButtons(window uintptr) error {
	state := titlebarOf(window)
	if state == nil || state.buttons == 0 {
		return nil
	}
	pixels, width, height, err := renderButtons(window)
	if err != nil {
		return err
	}
	section, err := newDIBSection(width, height)
	if err != nil {
		return fmt.Errorf("window buttons: %w", err)
	}
	defer section.free()
	section.setPixels(pixels)
	screen, _, err := procGetDC.Call(0)
	if screen == 0 {
		return fmt.Errorf("window buttons screen: %w", err)
	}
	// default: ReleaseDC of the context of the screen that GetDC gave answers whether it was released, which nothing else needs.
	defer procReleaseDC.Call(0, screen)
	size := [2]int32{width, height}
	origin := [2]int32{}
	// BLENDFUNCTION: AC_SRC_OVER, no flags, the constant alpha 255 and AC_SRC_ALPHA, the per-pixel alpha of premultiplied pixels.
	blend := uint32(255<<16 | 1<<24)
	if updated, _, err := procUpdateLayeredWindow.Call(state.buttons, screen, 0, uintptr(unsafe.Pointer(&size)), section.context,
		uintptr(unsafe.Pointer(&origin)), 0, uintptr(unsafe.Pointer(&blend)), ulwAlpha); updated == 0 {
		return fmt.Errorf("window buttons of window %#x UpdateLayeredWindow: %w", window, err)
	}
	return nil
}

// setButtonsDark draws the buttons of window in the dark or the light scheme, which the theme of its page gives. Call it on the UI
// thread.
func setButtonsDark(window uintptr, dark bool) error {
	state, err := titlebarState(window)
	if err != nil {
		return err
	}
	titlebars.Lock()
	changed := state.dark != dark
	state.dark = dark
	titlebars.Unlock()
	if !changed {
		return nil
	}
	return paintButtons(window)
}

// buttonAt is the index of the button of window under the screen point of a non-client mouse message, or -1.
func buttonAt(window, buttons, lParam uintptr) int {
	point := [2]int32{int32(int16(lParam)), int32(int16(lParam >> 16))}
	// default: ScreenToClient fails only for a window that is gone, whose point then lies outside the buttons.
	procScreenToClient.Call(buttons, uintptr(unsafe.Pointer(&point)))
	_, width, height, err := buttonsArea(window)
	shown := shownButtons(window)
	if err != nil || point[0] < 0 || point[1] < 0 || point[0] >= width || point[1] >= height {
		return -1
	}
	return int(point[0] / (width / int32(len(shown))))
}

// setButtonState sets the button under the pointer and the pressed button of window, -1 for none, and draws the buttons again when they
// changed.
func setButtonState(window uintptr, hot, pressed int) {
	state := titlebarOf(window)
	if state == nil {
		return
	}
	titlebars.Lock()
	changed := state.hot != hot || state.pressed != pressed
	state.hot, state.pressed = hot, pressed
	titlebars.Unlock()
	if changed {
		if err := paintButtons(window); err != nil {
			logError("window buttons", fmt.Sprintf("window %#x: %v", window, err))
		}
	}
}

// windowButtonsProc is the window procedure of the window of the buttons.
func windowButtonsProc(buttons, message, wParam, lParam uintptr) uintptr {
	// default: GetAncestor of a child window answers its parent, the window whose buttons it shows.
	window, _, _ := procGetAncestor.Call(buttons, gaParent)
	state := titlebarOf(window)
	if state == nil {
		// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer.
		result, _, _ := procDefWindowProcW.Call(buttons, message, wParam, lParam)
		return result
	}
	shown := shownButtons(window)
	switch message {
	case wmNcHitTest:
		if index := buttonAt(window, buttons, lParam); index >= 0 && buttonEnabled(window, shown[index]) {
			return shown[index].hitTest()
		}
		return htClient
	case wmNcMouseMove:
		index := buttonAt(window, buttons, lParam)
		if index >= 0 && !buttonEnabled(window, shown[index]) {
			index = -1
		}
		titlebars.Lock()
		pressed, tracking := state.pressed, state.tracking
		titlebars.Unlock()
		setButtonState(window, index, pressed)
		if !tracking {
			track := trackMouseEvent{flags: tmeLeave | tmeNonClient, track: buttons}
			track.size = uint32(unsafe.Sizeof(track))
			if done, _, err := procTrackMouseEvent.Call(uintptr(unsafe.Pointer(&track))); done == 0 {
				logError("window buttons", fmt.Sprintf("window %#x TrackMouseEvent: %v", window, err))
			} else {
				titlebars.Lock()
				state.tracking = true
				titlebars.Unlock()
			}
		}
		// The default window procedure opens the Snap layouts of Windows 11 over HTMAXBUTTON.
	case wmNcMouseLeave, wmMouseLeave:
		titlebars.Lock()
		state.tracking = false
		titlebars.Unlock()
		setButtonState(window, -1, -1)
		return 0
	case wmNcLButtonDown, wmNcLButtonDblClk:
		// The default window procedure would run the caption buttons of the system on this child window.
		if index := buttonAt(window, buttons, lParam); index >= 0 && buttonEnabled(window, shown[index]) {
			setButtonState(window, index, index)
		}
		return 0
	case wmNcLButtonUp:
		index := buttonAt(window, buttons, lParam)
		titlebars.Lock()
		pressed := state.pressed
		titlebars.Unlock()
		setButtonState(window, index, -1)
		if index >= 0 && index == pressed {
			runCommand(window, index)
		}
		return 0
	case wmCommand:
		if wParam>>16&0xFFFF == bnClicked {
			// The click of a BUTTON window of the buttons, which UI Automation sends through the Invoke pattern.
			runCommand(window, int(wParam&0xFFFF))
			return 0
		}
	case wmNcRButtonDown, wmNcRButtonUp, wmNcRButtonDblClk:
		return 0
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer.
	result, _, _ := procDefWindowProcW.Call(buttons, message, wParam, lParam)
	return result
}

// elementWindows are the BUTTON child windows of the window of the buttons buttons, from the first child.
func elementWindows(buttons uintptr) []uintptr {
	var children []uintptr
	for child := relatedWindow(buttons, gwChild); child != 0; child = relatedWindow(child, gwHwndNext) {
		children = append(children, child)
	}
	return children
}

// placeElements gives the window of the buttons buttons of window, width by height pixels, one BUTTON child window for each shown
// button at its place, with the name of its command and enabled when window takes the command; it creates and destroys the BUTTON
// windows that the shown buttons need.
func placeElements(window, buttons uintptr, width, height int32) error {
	shown := shownButtons(window)
	// default: IsZoomed sets no error that GetLastError reads, so its value is the whole answer.
	zoomed, _, _ := procIsZoomed.Call(window)
	children := elementWindows(buttons)
	for len(children) > len(shown) {
		extra := children[len(children)-1]
		children = children[:len(children)-1]
		if destroyed, _, err := procDestroyWindow.Call(extra); destroyed == 0 {
			return fmt.Errorf("window buttons of window %#x destroy a button element: %w", window, err)
		}
	}
	each := width / int32(len(shown))
	for index, button := range shown {
		name, err := sys.UTF16PtrFromString(button.name(zoomed != 0))
		if err != nil {
			return err
		}
		var child uintptr
		if index < len(children) {
			child = children[index]
		} else {
			// default: UTF16PtrFromString fails only for a text that holds NUL, and "BUTTON" holds none.
			class, _ := sys.UTF16PtrFromString("BUTTON")
			// WS_EX_NOPARENTNOTIFY keeps the creation from the parent notice, which lays the buttons out again.
			created, _, err := procCreateWindowExW.Call(wsExNoParentNote, uintptr(unsafe.Pointer(class)), uintptr(unsafe.Pointer(name)),
				wsChild|wsButtonVisible|bsPushButton, 0, 0, 0, 0, buttons, uintptr(index), 0, 0)
			if created == 0 {
				return fmt.Errorf("window buttons of window %#x button element: %w", window, err)
			}
			// default: SetWindowSubclass answers FALSE at a failure and sets no error that GetLastError reads.
			if done, _, _ := procSetWindowSubclass.Call(created, elementProcedure(), elementSubclass, 0); done == 0 {
				return fmt.Errorf("window buttons of window %#x button element subclass failed", window)
			}
			child = created
		}
		current := make([]uint16, 16)
		// default: GetWindowTextW answers 0 for an empty text, which differs from every name.
		length, _, _ := procElementTextW.Call(child, uintptr(unsafe.Pointer(&current[0])), uintptr(len(current)))
		if syscall.UTF16ToString(current[:length]) != button.name(zoomed != 0) {
			if set, _, err := procSetWindowTextW.Call(child, uintptr(unsafe.Pointer(name))); set == 0 {
				return fmt.Errorf("window buttons of window %#x button element name: %w", window, err)
			}
		}
		take := buttonEnabled(window, button)
		// default: IsWindowEnabled sets no error that GetLastError reads, so its value is the whole answer.
		if on, _, _ := procIsWindowEnabled.Call(child); (on != 0) != take {
			flag := uintptr(0)
			if take {
				flag = 1
			}
			// default: EnableWindow answers whether the window was disabled before, not a failure.
			procEnableWindow.Call(child, flag)
		}
		if placed, _, err := procSetWindowPos.Call(child, 0, uintptr(int32(index)*each), 0, uintptr(each), uintptr(height),
			swpNoZOrder|swpNoActivate); placed == 0 {
			return fmt.Errorf("window buttons of window %#x place a button element: %w", window, err)
		}
	}
	return nil
}

// elementProcedure is the subclass of a BUTTON window of the window buttons: its hit test passes the pointer to the window of the
// buttons, and its click tells the window of the buttons that the button was clicked without taking the focus or the mouse capture.
var elementProcedure = sync.OnceValue(func() uintptr {
	return syscall.NewCallback(func(element, message, wParam, lParam, _, _ uintptr) uintptr {
		switch message {
		case wmNcHitTest:
			return htTransparent
		case bmClick:
			// default: IsWindowEnabled sets no error that GetLastError reads, so its value is the whole answer.
			if on, _, _ := procIsWindowEnabled.Call(element); on != 0 {
				// default: GetDlgCtrlID and GetAncestor of a child window answer its id and its parent.
				id, _, _ := procGetDlgCtrlID.Call(element)
				// default: GetAncestor of a child window answers its parent.
				buttons, _, _ := procGetAncestor.Call(element, gaParent)
				// The window of the buttons runs the command, and the window may close during the call.
				// default: SendMessageW of WM_COMMAND answers 0, and the window shows its result.
				procSendCommand.Call(buttons, wmCommand, id|bnClicked<<16, element)
			}
			return 0
		}
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(element, message, wParam, lParam)
		return result
	})
})

// runCommand sends window the system command of its shown button index, as the caption buttons of the system send it, when window
// takes it.
func runCommand(window uintptr, index int) {
	shown := shownButtons(window)
	if index < 0 || index >= len(shown) || !buttonEnabled(window, shown[index]) {
		return
	}
	// default: IsZoomed sets no error that GetLastError reads, so its value is the whole answer.
	zoomed, _, _ := procIsZoomed.Call(window)
	// Sent, as the caption buttons of the system send it; the window may close during the call.
	// default: SendMessageW of WM_SYSCOMMAND answers 0 for a handled command, and the window shows its result.
	procSendCommand.Call(window, wmSysCommand, shown[index].command(zoomed != 0), 0)
}

// trackMouseEvent is a TRACKMOUSEEVENT.
type trackMouseEvent struct {
	size, flags uint32
	track       uintptr
	hoverTime   uint32
}

// buttonsWindow is the window of the window buttons of window, 0 for a window without them.
func buttonsWindow(window uintptr) uintptr {
	titlebars.Lock()
	defer titlebars.Unlock()
	if state := titlebars.of[window]; state != nil {
		return state.buttons
	}
	return 0
}

// topPlace is the window after which SetWindowPos places a child window of parent at the top of the child windows of parent: the
// window buttons of parent, so the child stands directly below them, or HWND_TOP for a parent without window buttons.
func topPlace(parent uintptr) uintptr {
	if buttons := buttonsWindow(parent); buttons != 0 {
		return buttons
	}
	return hwndTop
}
