//go:build windows

package windows

import (
	"fmt"
	"math"
	"runtime"
	"slices"
	"sync"
	"syscall"
	"testing"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	sys "golang.org/x/sys/windows"
)

// windowButtonsOf is the window of the window buttons of window, which the set of its title bar made.
func windowButtonsOf(t *testing.T, window uintptr) uintptr {
	t.Helper()
	class, _ := sys.UTF16PtrFromString(windowButtonsClass)
	// default: FindWindowExW answers 0 when window has no child window of the class, which the test reports.
	buttons, _, _ := procFindWindowExW.Call(window, 0, uintptr(unsafe.Pointer(class)), 0)
	if buttons == 0 {
		t.Fatalf("the window %#x has no window of the class %s", window, windowButtonsClass)
	}
	return buttons
}

// clientFrame is the frame of the child window child in the client pixels of window.
func clientFrame(t *testing.T, window, child uintptr) rect {
	t.Helper()
	frame, err := windowRect(child)
	if err != nil {
		t.Fatal(err)
	}
	origin := [2]int32{}
	if converted, _, err := procClientToScreen.Call(window, uintptr(unsafe.Pointer(&origin))); converted == 0 {
		t.Fatalf("the client origin of window %#x: %v", window, err)
	}
	return rect{frame.left - origin[0], frame.top - origin[1], frame.right - origin[0], frame.bottom - origin[1]}
}

// The window buttons fill the title bar at its right end above the other child windows, one button of 46 points for each command of
// the window, and the window controls are their room (docs/spec/hosts.md#window-buttons).
// contract: platform.windows.titlebar.buttons-fill-the-title-bar
func TestTheWindowButtonsFillTheTitlebar(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	content := testChild(t, window, wsChild, 0, 0, 100, 100)
	scale, err := windowScale(window)
	if err != nil {
		t.Fatal(err)
	}
	var client rect
	procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client)))
	for _, step := range []struct {
		height  float64
		style   uintptr
		buttons int32
	}{{40, wsOverlappedWindow, 3}, {56, wsOverlappedWindow, 3}, {40, wsOverlappedWindow &^ (wsMinimizeBox | wsMaximizeBox), 1}} {
		procSetWindowLongPtrW.Call(window, gwlStyle, step.style)
		if err := (implementation{}).SetTitlebarHeight(platform.Window(window), step.height); err != nil {
			t.Fatal(err)
		}
		procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client)))
		buttons := windowButtonsOf(t, window)
		if style, _, _ := procGetWindowLongPtrW.Call(buttons, gwlExStyle); style&wsExLayered == 0 {
			t.Fatalf("the window buttons have the extended style %#x, want a layered window", style)
		}
		if order := childrenFromTop(window); len(order) != 2 || order[0] != buttons || order[1] != content {
			t.Fatalf("the order from the top is %#x, want the buttons %#x above the content %#x", order, buttons, content)
		}
		width, height := int32(math.Round(buttonWidth*scale))*step.buttons, int32(math.Round(step.height*scale))
		if frame := clientFrame(t, window, buttons); frame != (rect{client.right - width, 0, client.right, height}) {
			t.Fatalf("a title bar of %v with %d buttons: the buttons lie at %+v, want %+v", step.height, step.buttons, frame,
				rect{client.right - width, 0, client.right, height})
		}
		controls, err := (implementation{}).WindowControls(platform.Window(window))
		if err != nil {
			t.Fatal(err)
		}
		want := platform.Rect{X: float64(client.right-width) / scale, W: float64(width) / scale, H: float64(height) / scale}
		if controls != want {
			t.Fatalf("a title bar of %v: the window controls are %+v, want the room of the buttons %+v", step.height, controls, want)
		}
	}
}

// buttonCentres are the centres of the window buttons of window in screen pixels, from the left to the right.
func buttonCentres(t *testing.T, window uintptr, count int32) [][2]int32 {
	t.Helper()
	frame, err := windowRect(windowButtonsOf(t, window))
	if err != nil {
		t.Fatal(err)
	}
	each := (frame.right - frame.left) / count
	var centres [][2]int32
	for index := range count {
		centres = append(centres, [2]int32{frame.left + index*each + each/2, (frame.top + frame.bottom) / 2})
	}
	return centres
}

// The window buttons answer the hit test of minimize, maximize and close, which brings the Snap layouts of Windows 11 over the maximize
// button and the commands of the buttons.
// contract: platform.windows.titlebar.buttons-answer-their-hit-test
func TestTheWindowButtonsAnswerTheHitTestOfTheirCommands(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	buttons := windowButtonsOf(t, window)
	for index, want := range []uintptr{htMinButton, htMaxButton, htClose} {
		centre := buttonCentres(t, window, 3)[index]
		if got, _, _ := procSendMessageW.Call(buttons, wmNcHitTest, 0, hitTestPoint(centre[0], centre[1])); got != want {
			t.Errorf("the hit test of button %d at %v answered %d, want %d", index, centre, got, want)
		}
	}
}

// The window buttons draw their glyphs in the text colour of the scheme of the page on a backplate that keeps the alpha 1, so the
// window of the buttons takes the pointer over each of their pixels.
// contract: platform.windows.titlebar.buttons-take-the-scheme
func TestTheWindowButtonsTakeTheSchemeOfThePage(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	for _, dark := range []bool{true, false, true} {
		if err := setButtonsDark(window, dark); err != nil {
			t.Fatal(err)
		}
		pixels, width, height, err := renderButtons(window)
		if err != nil {
			t.Fatal(err)
		}
		glyph := 0
		for y := range height {
			for x := range width / 3 {
				pixel := pixels[y*width+x]
				alpha, red, green, blue := pixel>>24, pixel>>16&0xFF, pixel>>8&0xFF, pixel&0xFF
				if alpha == 0 {
					t.Fatalf("the pixel %d, %d of the buttons has the alpha 0, which takes no pointer", x, y)
				}
				// The glyphs of an inactive window, as the hidden test window is, have the alpha 0x72 where they cover a pixel.
				if alpha < 0x40 {
					continue
				}
				glyph++
				// The pixels are premultiplied: white has each channel at the alpha, black at 0.
				if dark && (red+2 < alpha || green+2 < alpha || blue+2 < alpha) || !dark && (red > 2 || green > 2 || blue > 2) {
					t.Fatalf("the glyph pixel %d, %d of the scheme dark %v is %#08x, want %s", x, y, dark, pixel,
						map[bool]string{true: "white", false: "black"}[dark])
				}
			}
		}
		if glyph == 0 {
			t.Fatalf("the minimize button of the scheme dark %v holds no glyph pixel", dark)
		}
	}
}

// A surface host and the dialog host of a window with window buttons stand below the buttons, and a child window that the framework
// creates after the buttons, as the window of a WebView2 that it creates again, leaves them on top.
// contract: platform.windows.titlebar.top-windows-stay-below-the-buttons
func TestTheTopWindowsOfAWindowStayBelowItsWindowButtons(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	var controller byte
	registerTestWebview(t, window, unsafe.Pointer(&controller))
	webviewsMu.Lock()
	webviews[window].main = true
	webviewsMu.Unlock()
	content := testChild(t, window, wsChild, 0, 0, 100, 100)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	buttons := windowButtonsOf(t, window)
	first := testSurface(t, platform.Window(window))
	if order := childrenFromTop(window); len(order) != 3 || order[0] != buttons || order[1] != first || order[2] != content {
		t.Fatalf("the order from the top is %#x, want the buttons %#x, the host %#x and the content %#x", order, buttons, first, content)
	}
	if err := (implementation{}).MarkDialogSurface(windowPointer(first)); err != nil {
		t.Fatal(err)
	}
	second := testSurface(t, platform.Window(window))
	if order := childrenFromTop(window); len(order) != 4 || order[0] != buttons || order[1] != first || order[2] != second {
		t.Fatalf("the order from the top is %#x, want the buttons %#x, the dialog host %#x and the host %#x", order, buttons, first, second)
	}
	later := testChild(t, window, wsChild, 0, 0, 100, 100)
	// The system places a new child window at the bottom of its siblings, so the buttons stay on top and the later child window is last.
	if order := childrenFromTop(window); len(order) != 5 || order[0] != buttons || order[4] != later {
		t.Fatalf("the order from the top is %#x, want the buttons %#x on top and the later child window %#x last", order, buttons, later)
	}
}

// wsExNoRedirectionBitmap is WS_EX_NOREDIRECTIONBITMAP (winuser.h).
const wsExNoRedirectionBitmap = 0x00200000

// A window without a redirection bitmap, as GPUI creates its windows, gets its window buttons as every other window does: the
// measurement of the Rust host shows the pixels of a layered child window over such a window.
// contract: platform.windows.titlebar.buttons-fill-the-title-bar
func TestAWindowWithoutARedirectionBitmapGetsItsWindowButtons(t *testing.T) {
	holdDesktop(t)
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	class, _ := sys.UTF16PtrFromString("STATIC")
	title, _ := sys.UTF16PtrFromString("soksak test window")
	window, _, err := procCreateWindowExW.Call(wsExNoRedirectionBitmap, uintptr(unsafe.Pointer(class)), uintptr(unsafe.Pointer(title)),
		wsOverlappedWindow, 0, 0, 640, 480, 0, 0, 0, 0)
	if window == 0 {
		t.Fatalf("the test window was not created: %v", err)
	}
	defer destroyTestWindow(t, window)
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	buttons := windowButtonsOf(t, window)
	if style, _, _ := procGetWindowLongPtrW.Call(buttons, gwlExStyle); style&wsExLayered == 0 {
		t.Fatalf("the window buttons have the extended style %#x, want a layered window", style)
	}
}

// The UI Automation interfaces that the element test of the window buttons calls (UIAutomationClient.h).
var (
	clsidUIAutomation    = sys.GUID{Data1: 0xff48dba4, Data2: 0x60ef, Data3: 0x4201, Data4: [8]byte{0xaa, 0x87, 0x54, 0x10, 0x3e, 0xef, 0x59, 0x4e}}
	iidUIAutomation      = sys.GUID{Data1: 0x30cbe57d, Data2: 0xd9d0, Data3: 0x452a, Data4: [8]byte{0xab, 0x13, 0x7a, 0xc5, 0xac, 0x48, 0x25, 0xee}}
	iidInvokePattern     = sys.GUID{Data1: 0xfb377fbe, Data2: 0x8ea6, Data3: 0x46d5, Data4: [8]byte{0x9c, 0x73, 0x64, 0x99, 0x64, 0x2d, 0x30, 0x59}}
	procUIASysFreeString = sys.NewLazySystemDLL("oleaut32.dll").NewProc("SysFreeString")
)

const (
	automationElementFromHandle = 6
	elementCurrentPatternAs     = 14
	elementCurrentControlType   = 21
	elementCurrentName          = 23
	invokePatternInvoke         = 3
	uiaButtonControlTypeID      = 50000
	uiaInvokePatternID          = 10000
	elementTestCommandsSubclass = 0x74657374
)

// buttonRead is the control type and the name of the UI Automation element of a window.
type buttonRead struct {
	controlType int32
	name        string
}

// buttonReads are the reads of the elements of windows, or the failure that ended them.
type buttonReads struct {
	reads []buttonRead
	err   error
}

// readButton reads the UI Automation element of the window element through automation and invokes it when invoke holds.
func readButton(automation, element uintptr, invoke bool) (buttonRead, error) {
	var read buttonRead
	var item uintptr
	if result := comCall(automation, automationElementFromHandle, element, uintptr(unsafe.Pointer(&item))); failedResult(result) || item == 0 {
		return read, fmt.Errorf("ElementFromHandle of %#x: HRESULT %#x", element, result)
	}
	defer comCall(item, slotRelease)
	if result := comCall(item, elementCurrentControlType, uintptr(unsafe.Pointer(&read.controlType))); failedResult(result) {
		return read, fmt.Errorf("CurrentControlType: HRESULT %#x", result)
	}
	var text *uint16
	if result := comCall(item, elementCurrentName, uintptr(unsafe.Pointer(&text))); failedResult(result) {
		return read, fmt.Errorf("CurrentName: HRESULT %#x", result)
	}
	read.name = sys.UTF16PtrToString(text)
	// default: SysFreeString returns nothing and sets no error.
	procUIASysFreeString.Call(uintptr(unsafe.Pointer(text)))
	if !invoke {
		return read, nil
	}
	var pattern uintptr
	if result := comCall(item, elementCurrentPatternAs, uiaInvokePatternID, uintptr(unsafe.Pointer(&iidInvokePattern)),
		uintptr(unsafe.Pointer(&pattern))); failedResult(result) || pattern == 0 {
		return read, fmt.Errorf("the Invoke pattern of %s: HRESULT %#x", read.name, result)
	}
	defer comCall(pattern, slotRelease)
	if result := comCall(pattern, invokePatternInvoke); failedResult(result) {
		return read, fmt.Errorf("the Invoke of %s: HRESULT %#x", read.name, result)
	}
	return read, nil
}

// readButtons reads the UI Automation element of each window of elements in their order, and invokes each when invoke holds, on a
// thread of its own in the multithreaded apartment, as a client of UI Automation does: UI Automation reaches the windows of the test
// thread through their messages, which that thread runs meanwhile.
func readButtons(elements []uintptr, invoke bool) <-chan buttonReads {
	done := make(chan buttonReads, 1)
	routine.Go("test-ui-automation", func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		if err := sys.CoInitializeEx(0, sys.COINIT_MULTITHREADED); err != nil {
			done <- buttonReads{err: fmt.Errorf("COM: %w", err)}
			return
		}
		defer sys.CoUninitialize()
		var automation uintptr
		if result, _, _ := procCoCreateInstance.Call(uintptr(unsafe.Pointer(&clsidUIAutomation)), 0, classContextInProcess,
			uintptr(unsafe.Pointer(&iidUIAutomation)), uintptr(unsafe.Pointer(&automation))); failedResult(result) {
			done <- buttonReads{err: fmt.Errorf("UI Automation was not created: HRESULT %#x", result)}
			return
		}
		defer comCall(automation, slotRelease)
		var reads []buttonRead
		for _, element := range elements {
			read, err := readButton(automation, element, invoke)
			if err != nil {
				done <- buttonReads{reads: reads, err: err}
				return
			}
			reads = append(reads, read)
		}
		done <- buttonReads{reads: reads}
	})
	return done
}

// awaitButtons runs the messages of the test thread until the reads of done arrive, for at most ten seconds. The arrival is no message
// of the thread, so the wait looks for it every 10 ms.
func awaitButtons(t *testing.T, done <-chan buttonReads) []buttonRead {
	t.Helper()
	var got *buttonReads
	for start := time.Now(); got == nil && time.Since(start) < 10*time.Second; {
		runMessagesFor(10 * time.Millisecond)
		select {
		case reads := <-done:
			got = &reads
		default:
		}
	}
	if got == nil {
		t.Fatal("UI Automation did not answer within the wait")
	}
	if got.err != nil {
		t.Fatal(got.err)
	}
	return got.reads
}

// elementCommands are the system commands that the window of the element test received, which its subclass records and answers as
// handled.
var elementCommands []uintptr

var recordCommands = sync.OnceValue(func() uintptr {
	return syscall.NewCallback(func(window, message, wParam, lParam, _, _ uintptr) uintptr {
		if message == wmSysCommand {
			elementCommands = append(elementCommands, wParam&0xFFF0)
			return 0
		}
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
		return result
	})
})

// Each window button is a button element of UI Automation with the name of its command and the Invoke pattern, which sends the window
// the command of the button, as the caption buttons of the system are; the BUTTON window of each passes the pointer to the window of the
// buttons, and a window that takes neither minimize nor maximize shows close alone (docs/spec/hosts.md#window-buttons).
// contract: platform.windows.titlebar.buttons-are-elements
func TestTheWindowButtonsAreButtonElementsThatRunTheirCommands(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	elementCommands = nil
	if done, _, _ := procSetWindowSubclass.Call(window, recordCommands(), elementTestCommandsSubclass, 0); done == 0 {
		t.Fatal("the commands of the test window are not recorded")
	}
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	buttons := windowButtonsOf(t, window)
	elements := elementWindows(buttons)
	if len(elements) != 3 {
		t.Fatalf("the window buttons have %d BUTTON windows, want 3", len(elements))
	}
	frame, err := windowRect(buttons)
	if err != nil {
		t.Fatal(err)
	}
	each := (frame.right - frame.left) / 3
	names := []string{"Minimize", "Maximize", "Close"}
	for index, element := range elements {
		place, err := windowRect(element)
		if err != nil {
			t.Fatal(err)
		}
		if want := (rect{frame.left + int32(index)*each, frame.top, frame.left + int32(index+1)*each, frame.bottom}); place != want {
			t.Errorf("the place of the element %s is %v, want %v", names[index], place, want)
		}
		if hit, _, _ := procSendMessageW.Call(element, wmNcHitTest, 0, hitTestPoint(place.left+1, place.top+1)); hit != htTransparent {
			t.Errorf("the hit test of the element %s answered %d, want HTTRANSPARENT", names[index], hit)
		}
	}
	reads := awaitButtons(t, readButtons(elements, true))
	for index, read := range reads {
		if read.controlType != uiaButtonControlTypeID || read.name != names[index] {
			t.Errorf("the element %d is the control type %d named %q, want a button named %q", index, read.controlType, read.name, names[index])
		}
	}
	for start := time.Now(); len(elementCommands) < 3 && time.Since(start) < 5*time.Second; {
		runMessagesFor(10 * time.Millisecond)
	}
	if want := []uintptr{scMinimize, scMaximize, scClose}; !slices.Equal(elementCommands, want) {
		t.Errorf("the Invoke of the buttons sent the commands %#x, want %#x", elementCommands, want)
	}
	procSetWindowLongPtrW.Call(window, gwlStyle, wsOverlappedWindow&^(wsMinimizeBox|wsMaximizeBox))
	if err := (implementation{}).SetTitlebarHeight(platform.Window(window), 40); err != nil {
		t.Fatal(err)
	}
	elements = elementWindows(buttons)
	if len(elements) != 1 {
		t.Fatalf("a window without minimize and maximize has %d elements, want 1", len(elements))
	}
	if reads := awaitButtons(t, readButtons(elements, false)); reads[0].name != "Close" {
		t.Errorf("the element of a window without minimize and maximize is named %q, want Close", reads[0].name)
	}
}

// runMessagesFor waits up to duration for a message of the test thread and runs the messages that it holds then.
func runMessagesFor(duration time.Duration) {
	// default: the wait answers at the next message or after the duration, and either way the messages that wait are run.
	procMsgWaitForMultipleObjects.Call(0, 0, 0, uintptr(duration.Milliseconds()), qsAllInput)
	var message [48]byte // MSG
	for {
		if got, _, _ := procPeekMessageW.Call(uintptr(unsafe.Pointer(&message[0])), 0, 0, 0, pmRemove); got == 0 {
			return
		}
		procTranslateMessage.Call(uintptr(unsafe.Pointer(&message[0])))
		procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message[0])))
	}
}
