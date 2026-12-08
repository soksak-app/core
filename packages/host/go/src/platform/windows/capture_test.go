//go:build windows && diagnostics

package windows

import (
	"bytes"
	"compress/zlib"
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"image"
	"image/png"
	"io"
	"io/fs"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	procCreateSolidBrush = gdi32.NewProc("CreateSolidBrush")
	procRedrawWindow     = user32.NewProc("RedrawWindow")
	procDwmFlush         = dwmapi.NewProc("DwmFlush")
)

// testStillTokens gives the stills of the tests their tokens, above the tokens of the recording tests, so no end of a test ends a
// wait of another.
var testStillTokens = func() *atomic.Uint64 {
	var tokens atomic.Uint64
	tokens.Store(1 << 41)
	return &tokens
}()

// testTime is the time after which a test ends the wait of its capture call, so a capture that waits for a frame that never comes
// fails the test with the end of its wait instead of holding the desktop lock for ever.
const testTime = 30 * time.Second

// inTestTime calls call with token and ends the wait of token once testTime passed, unless call returned before.
func inTestTime(token uint64, call func(token uint64)) {
	returned := make(chan struct{})
	timer := make(chan struct{})
	go func() {
		defer close(timer)
		select {
		case <-returned:
		case <-time.After(testTime):
			captureEndWait(token, fmt.Sprintf("the test time of %d s", int(testTime/time.Second)))
		}
	}()
	defer func() {
		close(returned)
		<-timer
	}()
	call(token)
}

// redrawEverything is RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW: the window and its child windows are drawn before
// RedrawWindow returns.
const redrawEverything = 0x0001 | 0x0004 | 0x0080 | 0x0100

// The colours of the windows of the capture tests, as COLORREF (0x00BBGGRR) for their brushes.
const (
	testRed   = 0x000000FF
	testBlue  = 0x00FF0000
	testGreen = 0x0000FF00
)

// captureClasses registers each colour class of the capture tests once.
var captureClasses struct {
	sync.Mutex
	registered map[uint32]bool
}

// colourClass is the name of a window class whose windows the system fills with colour, registered on first use.
func colourClass(t *testing.T, colour uint32) *uint16 {
	t.Helper()
	name, _ := sys.UTF16PtrFromString(fmt.Sprintf("soksak-capture-%06x", colour))
	captureClasses.Lock()
	defer captureClasses.Unlock()
	if captureClasses.registered[colour] {
		return name
	}
	brush, _, err := procCreateSolidBrush.Call(uintptr(colour))
	if brush == 0 {
		t.Fatalf("the brush %06x: %v", colour, err)
	}
	instance, _, _ := procGetModuleHandleW.Call(0)
	class := windowClass{instance: instance, proc: procDefWindowProcW.Addr(), className: name, background: brush}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		t.Fatalf("the window class %06x: %v", colour, err)
	}
	if captureClasses.registered == nil {
		captureClasses.registered = map[uint32]bool{}
	}
	captureClasses.registered[colour] = true
	return name
}

// colourWindow creates a window of the UI thread filled with colour, with the style and the place (x, y, width, height) given in pixels
// of the screen, or in pixels of the client area of parent for a child window. The thread is aware of the DPI of each monitor while it
// creates the window, so the window counts in pixels of the screen, as the frames do. Call it on the UI thread.
func colourWindow(t *testing.T, colour uint32, style, parent uintptr, x, y, width, height int32) uintptr {
	class := colourClass(t, colour)
	var window uintptr
	if err := inPixels(func() error {
		created, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), 0, style, uintptr(x), uintptr(y), uintptr(width),
			uintptr(height), parent, 0, 0, 0)
		if created == 0 {
			return err
		}
		window = created
		return nil
	}); err != nil {
		t.Errorf("the window %06x: %v", colour, err)
	}
	return window
}

// shownColourWindows are a red top-level window with a blue child window over its client area, and a green window that it owns
// over its client area, all on the screen and drawn.
type shownColourWindows struct {
	window, child, owned uintptr
}

// showColourWindows creates the windows of shownColourWindows on the UI thread, draws them and waits until the desktop window manager
// composed them; the end of the test destroys them.
func showColourWindows(t *testing.T) shownColourWindows {
	t.Helper()
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	var shown shownColourWindows
	onUI(t, func() {
		shown.window = colourWindow(t, testRed, wsOverlappedWindow|wsVisible, 0, 120, 120, 480, 360)
		if shown.window == 0 {
			return
		}
		shown.child = colourWindow(t, testBlue, wsVisibleChild, shown.window, 20, 20, 120, 90)
		origin := clientPoint(t, shown.window, 240, 60)
		shown.owned = colourWindow(t, testGreen, wsPopup|wsVisible, shown.window, origin[0], origin[1], 140, 100)
		for _, window := range []uintptr{shown.window, shown.owned} {
			if drawn, _, err := procRedrawWindow.Call(window, 0, 0, redrawEverything); drawn == 0 {
				t.Errorf("the window %#x was not drawn: %v", window, err)
			}
		}
	})
	t.Cleanup(func() {
		onUI(t, func() {
			for _, window := range []uintptr{shown.owned, shown.window} {
				destroyTestWindow(t, window)
			}
		})
	})
	if result, _, _ := procDwmFlush.Call(); failedResult(result) {
		t.Fatal(resultError("DwmFlush", result))
	}
	return shown
}

// clientPoint is the point (x, y) of the client area of window in pixels of the screen. Call it on the UI thread.
func clientPoint(t *testing.T, window uintptr, x, y int32) [2]int32 {
	point := [2]int32{x, y}
	if err := inPixels(func() error {
		if converted, _, err := procClientToScreen.Call(window, uintptr(unsafe.Pointer(&point))); converted == 0 {
			return err
		}
		return nil
	}); err != nil {
		t.Errorf("the point of window %#x: %v", window, err)
	}
	return point
}

// pixelAt is the colour of the PNG picture at the point of the screen, in the picture of the rectangle area of the screen.
func pixelAt(t *testing.T, picture image.Image, area rect, screen [2]int32) [4]uint8 {
	t.Helper()
	r, g, b, a := picture.At(int(screen[0]-area.left), int(screen[1]-area.top)).RGBA()
	return [4]uint8{uint8(r >> 8), uint8(g >> 8), uint8(b >> 8), uint8(a >> 8)}
}

// pngChunks returns the kinds and the bodies of the chunks of a PNG in their order.
func pngChunks(t *testing.T, data []byte) (kinds []string, bodies [][]byte) {
	t.Helper()
	if !bytes.HasPrefix(data, pngSignature) {
		t.Fatalf("the still is no PNG: % x", data[:min(8, len(data))])
	}
	for rest := data[8:]; len(rest) >= 12; {
		length := binary.BigEndian.Uint32(rest)
		kinds = append(kinds, string(rest[4:8]))
		bodies = append(bodies, rest[8:8+length])
		rest = rest[12+length:]
	}
	return kinds, bodies
}

// iccProfileOf is the ICC profile of the iCCP chunk of a PNG.
func iccProfileOf(t *testing.T, data []byte) []byte {
	t.Helper()
	kinds, bodies := pngChunks(t, data)
	if len(kinds) < 2 || kinds[0] != "IHDR" || kinds[1] != "iCCP" {
		t.Fatalf("the chunks of the still are %v, want IHDR then iCCP", kinds)
	}
	name, compressed, found := bytes.Cut(bodies[1], []byte{0})
	if !found || len(name) == 0 || compressed[0] != 0 {
		t.Fatalf("the iCCP chunk has no name or no zlib method: % x", bodies[1][:min(16, len(bodies[1]))])
	}
	reader, err := zlib.NewReader(bytes.NewReader(compressed[1:]))
	if err != nil {
		t.Fatal(err)
	}
	profile, err := io.ReadAll(reader)
	if err != nil {
		t.Fatal(err)
	}
	return profile
}

// A still holds the pixels of the window as the desktop window manager composed them: its client area, the child window over it and
// the window that it owns over it, each with its colour, and the PNG names the colour space of the display by its ICC profile.
// contract: platform.windows.capture.still-holds-the-composed-window
func TestAStillHoldsTheWindowItsChildWindowAndItsOwnedWindow(t *testing.T) {
	holdDesktop(t)
	shown := showColourWindows(t)
	path := filepath.Join(t.TempDir(), "window.png")
	var err error
	inTestTime(testStillTokens.Add(1), func(token uint64) { err = (implementation{}).CaptureStill(int(shown.window), path, token) })
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	picture, err := png.Decode(bytes.NewReader(data))
	if err != nil {
		t.Fatal(err)
	}
	var area rect
	var points [3][2]int32
	onUI(t, func() {
		for _, window := range []uintptr{shown.window, shown.owned} {
			bounds, err := frameBounds(window)
			if err != nil {
				t.Error(err)
				return
			}
			area = union(area, bounds)
		}
		points = [3][2]int32{clientPoint(t, shown.window, 60, 200), clientPoint(t, shown.window, 80, 65), clientPoint(t, shown.owned, 70, 50)}
	})
	if size := picture.Bounds().Size(); size.X != int(area.right-area.left) || size.Y != int(area.bottom-area.top) {
		t.Fatalf("the still is %v, want the %d × %d pixels of the windows", size, area.right-area.left, area.bottom-area.top)
	}
	for index, want := range [][4]uint8{{255, 0, 0, 255}, {0, 0, 255, 255}, {0, 255, 0, 255}} {
		if got := pixelAt(t, picture, area, points[index]); got != want {
			t.Errorf("the pixel at %v is %v, want %v", points[index], got, want)
		}
	}
	profile, err := displayProfile(shown.window)
	if err != nil {
		t.Fatal(err)
	}
	if got := iccProfileOf(t, data); !bytes.Equal(got, profile) {
		t.Fatalf("the still names a profile of %d bytes, want the %d bytes of the profile of the display", len(got), len(profile))
	}
}

// contract: platform.windows.capture.still-holds-the-composed-window
func TestTheWindowNumbersAreTheWindowAndTheWindowsThatItOwns(t *testing.T) {
	holdDesktop(t)
	shown := showColourWindows(t)
	var numbers []int
	var err error
	onUI(t, func() { numbers, err = (implementation{}).WindowNumbers(platform.Window(shown.window)) })
	if err != nil {
		t.Fatal(err)
	}
	if want := []int{int(shown.window), int(shown.owned)}; fmt.Sprint(numbers) != fmt.Sprint(want) {
		t.Fatalf("window numbers %v, want %v", numbers, want)
	}
}

// The owner chain ends at a window without an owner, also while the thread holds the last error of an earlier call, which GetWindow
// keeps for such a window, and at a window that is gone, which no window owns.
// contract: platform.windows.capture.still-holds-the-composed-window
func TestTheOwnerChainEndsAtAWindowWithoutAnOwnerAndAtAWindowThatIsGone(t *testing.T) {
	holdDesktop(t)
	shown := showColourWindows(t)
	var answers []string
	onUI(t, func() {
		// SetLastError returns no value.
		procSetLastError.Call(5) // ERROR_ACCESS_DENIED
		unowned, err := ownedBy(shown.window, shown.owned)
		answers = append(answers, fmt.Sprint(unowned, err))
		held, err := ownedBy(shown.owned, shown.window)
		answers = append(answers, fmt.Sprint(held, err))
		gone := colourWindow(t, testRed, wsOverlappedWindow, 0, 120, 120, 200, 150)
		destroyTestWindow(t, gone)
		left, err := ownedBy(gone, shown.window)
		answers = append(answers, fmt.Sprint(left, err))
	})
	if want := "[false <nil> true <nil> false <nil>]"; fmt.Sprint(answers) != want {
		t.Fatalf("the owner chain answered %v, want %v", answers, want)
	}
}

// contract: platform.windows.capture.still-of-a-window-off-the-screen-is-refused
func TestAStillOfAWindowThatIsNotOnTheScreenIsRefused(t *testing.T) {
	holdDesktop(t)
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	var window uintptr
	onUI(t, func() { window = colourWindow(t, testRed, wsOverlappedWindow, 0, 120, 120, 200, 150) })
	t.Cleanup(func() { onUI(t, func() { destroyTestWindow(t, window) }) })
	path := filepath.Join(t.TempDir(), "window.png")
	var err error
	inTestTime(testStillTokens.Add(1), func(token uint64) { err = (implementation{}).CaptureStill(int(window), path, token) })
	want := fmt.Sprintf("still capture failed: window %d is not on screen", window)
	if err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
	if _, err := os.Stat(path); !errors.Is(err, fs.ErrNotExist) {
		t.Fatalf("the refused still left a file: %v", err)
	}
}

// setExtendedStyle sets the extended style of window. Call it on the UI thread.
func setExtendedStyle(t *testing.T, window, style uintptr) {
	// SetWindowLongPtrW answers the earlier style, which may be 0, so the test reads the style back.
	procSetWindowLongPtrW.Call(window, gwlExStyle, style)
	if set, _, _ := procGetWindowLongPtrW.Call(window, gwlExStyle); set&style != style {
		t.Errorf("the extended style of window %#x is %#x, want %#x", window, set, style)
	}
}

// Windows.Graphics.Capture takes a window without an owner or with WS_EX_APPWINDOW, and the still prints an owned window and a tool
// window, which CreateForWindow refuses.
// contract: platform.windows.capture.still-holds-the-composed-window
func TestTheStillPrintsTheWindowsThatTheCaptureDoesNotTake(t *testing.T) {
	holdDesktop(t)
	shown := showColourWindows(t)
	var framed, owned, appOwned, tool bool
	var appWindow, toolWindow uintptr
	onUI(t, func() {
		appWindow = colourWindow(t, testGreen, wsPopup|wsVisible, shown.window, 0, 0, 40, 40)
		setExtendedStyle(t, appWindow, wsExAppWindow)
		toolWindow = colourWindow(t, testBlue, wsPopup|wsVisible, 0, 0, 0, 40, 40)
		setExtendedStyle(t, toolWindow, wsExToolWindow)
		framed, owned = framedWindow(shown.window), framedWindow(shown.owned)
		appOwned, tool = framedWindow(appWindow), framedWindow(toolWindow)
	})
	t.Cleanup(func() {
		onUI(t, func() {
			destroyTestWindow(t, appWindow)
			destroyTestWindow(t, toolWindow)
		})
	})
	if !framed || owned || !appOwned || tool {
		t.Fatalf("framed: window %v, owned %v, owned app window %v, tool window %v; want true, false, true, false", framed, owned,
			appOwned, tool)
	}
	picture, err := printedPicture(shown.owned)
	if err != nil {
		t.Fatal(err)
	}
	center := (picture.height/2*picture.width + picture.width/2) * 4
	if got := picture.pixels[center : center+4]; got[0] != 0 || got[1] != 255 || got[2] != 0 || got[3] != 255 {
		t.Fatalf("the printed owned window holds the BGRA pixel %v at its centre, want green", got)
	}
}

// The desktop window manager composes no frame of a minimized window, so the still of a window that left the screen after the still
// chose it waits for a first frame that does not come; the end of the request of the still ends that wait, and the still answers
// the end and the reason.
// contract: platform.windows.capture.still-ends-with-its-request
func TestAStillOfAWindowThatLeftTheScreenAnswersTheEndOfItsRequest(t *testing.T) {
	holdDesktop(t)
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	var window uintptr
	var area rect
	var minimized bool
	onUI(t, func() {
		window = colourWindow(t, testRed, wsOverlappedWindow|wsVisible, 0, 120, 120, 200, 150)
		if window == 0 {
			return
		}
		var err error
		if area, err = frameBounds(window); err != nil {
			t.Error(err)
			return
		}
		// silent: ShowWindow answers whether the window was visible before, which the test does not judge.
		procShowWindow.Call(window, swMinimize)
		iconic, _, _ := procIsIconic.Call(window)
		minimized = iconic != 0
	})
	t.Cleanup(func() { onUI(t, func() { destroyTestWindow(t, window) }) })
	if !minimized {
		t.Fatalf("the window %#x is not minimized", window)
	}
	path := filepath.Join(t.TempDir(), "window.png")
	token := testStillTokens.Add(1)
	answer := make(chan error, 1)
	go func() {
		answer <- answerStill(window, token, func(token uint64) error { return stillOf(window, []uintptr{window}, area, path, token) })
	}()
	captureEndWait(token, "the end of the test request")
	err := <-answer
	want := fmt.Sprintf("still capture did not answer before the end of the test request: window %d left the screen before its first frame", window)
	if err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
	if _, err := os.Stat(path); !errors.Is(err, fs.ErrNotExist) {
		t.Fatalf("the ended still left a file: %v", err)
	}
}

// contract: platform.windows.layout.settle-state-lists-the-open-transactions, platform.windows.presentation.settle-state-lists-the-settled-waits
func TestTheSettleStateListsTheOpenTransactions(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	answers := &layoutAnswers{}
	beginLayout(t, window, 4, answers)
	layoutDrawnNoticed(window, 4)
	beginLayout(t, window, 5, answers)
	settled, _ := afterSettled(t, window, nil)
	var state struct {
		HoldOpen bool             `json:"holdOpen"`
		Layouts  []map[string]any `json:"layouts"`
		Waits    []map[string]any `json:"waits"`
	}
	if err := json.Unmarshal([]byte((implementation{}).SettleState()), &state); err != nil {
		t.Fatal(err)
	}
	want := map[string]any{"window": float64(window), "ticket": float64(4), "committing": false, "joins": float64(0),
		"unresolved": float64(0), "waiting": float64(1)}
	var found bool
	for _, layout := range state.Layouts {
		if layout["window"] == float64(window) {
			found = reflect.DeepEqual(layout, want)
			if !found {
				t.Fatalf("the transaction of the window is %v, want %v", layout, want)
			}
		}
	}
	if state.HoldOpen || !found || len(state.Waits) != 1 || state.Waits[0]["window"] != float64(window) ||
		state.Waits[0]["stage"] != settleTransaction {
		t.Fatalf("settle state %+v, want no hold, the transaction of the window and its settled wait at the transaction", state)
	}
	if ms, ok := state.Waits[0]["ms"].(float64); !ok || ms < 0 {
		t.Fatalf("the settled wait reports %v ms since its request", state.Waits[0]["ms"])
	}
	if err := (implementation{}).CancelLayout(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	if strings.Contains((implementation{}).SettleState(), fmt.Sprintf(`"window":%d,`, window)) {
		t.Fatal("the settle state keeps a cancelled transaction or the answered settled wait")
	}
	if !settled.answered || settled.err != nil {
		t.Fatalf("the settled wait answered %+v after the cancel, want its answer", *settled)
	}
}

// contract: platform.windows.layout.trace-records-begin-and-commit
func TestTheTraceRecordsTheBeginAndTheEndOfEachTransaction(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	answers := &layoutAnswers{}
	(implementation{}).LayoutTraceStart()
	beginLayout(t, window, 1, answers)
	if !commitLayout(window, 1) {
		t.Fatal("the open preparation did not commit")
	}
	beginLayout(t, window, 2, answers)
	if err := (implementation{}).CancelLayout(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	records, err := (implementation{}).LayoutTraceStop()
	if err != nil {
		t.Fatal(err)
	}
	if len(records) != 2 || records[0].Ticket != 1 || records[0].CommitPath != "present" || records[1].Ticket != 2 ||
		records[1].CommitPath != "cancel" {
		t.Fatalf("records %+v, want ticket 1 presented and ticket 2 cancelled", records)
	}
	for _, record := range records {
		if !(record.Begun <= record.Committed) || record.OpenAtCommit != 0 || !math.IsNaN(record.Flushed) ||
			!math.IsNaN(record.Displayed) || !math.IsNaN(record.Refreshed) {
			t.Fatalf("record %+v, want a begin before the commit, nothing open and no paint", record)
		}
	}
	if again, err := (implementation{}).LayoutTraceStop(); err != nil || len(again) != 0 {
		t.Fatalf("a stopped trace answered %v %v", again, err)
	}
}
