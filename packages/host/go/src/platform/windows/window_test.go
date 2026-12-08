//go:build windows

package windows

import (
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"reflect"
	"regexp"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"
	"unicode/utf16"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

const (
	wsOverlappedWindow = 0x00CF0000
	eInvalidArg        = 0x80070057
)

// desktopLock is the name of the desktop lock of the Windows tests of both hosts, a mutex of the session that the Rust tests take
// under the same name.
const desktopLock = `Local\soksak-windows-desktop-tests`

// lockReport is the time after which a test that waits for the desktop lock writes again which test of this process holds it. No
// event announces that a wait is long, so the wait wakes at this interval only to write that line; it ends only when the lock is free.
const lockReport = 60 * time.Second

// desktopHolder names the test of this process that holds the desktop lock, which a test that waits long names.
var desktopHolder struct {
	sync.Mutex
	name string
}

// holdDesktop takes the desktop lock for the test until its end. The windows, the foreground window, the keyboard focus, the cursor
// and the input of the system belong to the one desktop of the session, so a test that shows a window, moves the foreground or the
// focus, sends input or captures a window on the screen changes what another such test reads; each of them holds the lock, so they
// run one at a time in a process and across the test processes of the Go and the Rust host. A mutex belongs to the thread that took
// it, so the test keeps its thread until the release, and a release that fails or runs on another thread fails the test. The thread
// handles its messages while it waits, so a thread that owns a window answers the messages that the holder of the lock sends to it.
// A lock that an ended test process left is taken over (WAIT_ABANDONED), because the desktop holds no state of the lock. The thread
// requires the display and the system from the hold to the release (awake) (docs/spec/verification.md#windows-desktop-lock).
func holdDesktop(t *testing.T) {
	t.Helper()
	runtime.LockOSThread()
	// silent: the constant name holds no NUL, so the conversion has no error.
	name, _ := sys.UTF16PtrFromString(desktopLock)
	// CreateMutex answers ERROR_ALREADY_EXISTS with the handle of a lock that another test made, so only a missing handle fails.
	lock, err := sys.CreateMutex(nil, false, name)
	if lock == 0 {
		runtime.UnlockOSThread()
		t.Fatalf("the desktop lock: %v", err)
	}
	began := time.Now()
	for {
		waited, _, err := procMsgWaitForMultipleObjects.Call(1, uintptr(unsafe.Pointer(&lock)), 0, uintptr(lockReport.Milliseconds()), qsAllInput)
		if uint32(waited) == sys.WAIT_OBJECT_0 || uint32(waited) == sys.WAIT_ABANDONED {
			break
		}
		if uint32(waited) == sys.WAIT_OBJECT_0+1 {
			var message [48]byte // MSG
			for {
				if got, _, _ := procPeekMessageW.Call(uintptr(unsafe.Pointer(&message[0])), 0, 0, 0, pmRemove); got == 0 {
					break
				}
				procTranslateMessage.Call(uintptr(unsafe.Pointer(&message[0])))
				procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message[0])))
			}
			continue
		}
		if uint32(waited) != uint32(sys.WAIT_TIMEOUT) {
			runtime.UnlockOSThread()
			t.Fatalf("the wait for the desktop lock answered %#x: %v", waited, err)
		}
		desktopHolder.Lock()
		holder := desktopHolder.name
		desktopHolder.Unlock()
		if holder == "" {
			holder = "a test of another process"
		}
		// The line goes to the standard error of the process at once, not to the output of the test that go test keeps until it ends.
		if _, err := fmt.Fprintf(os.Stderr, "%s has waited %d s for the desktop lock, which %s holds\n", t.Name(),
			int(time.Since(began).Seconds()), holder); err != nil {
			t.Errorf("the line of a long wait for the desktop lock was not written: %v", err)
		}
	}
	desktopHolder.Lock()
	desktopHolder.name = t.Name()
	desktopHolder.Unlock()
	owner := sys.GetCurrentThreadId()
	t.Cleanup(func() {
		desktopHolder.Lock()
		desktopHolder.name = ""
		desktopHolder.Unlock()
		if thread := sys.GetCurrentThreadId(); thread != owner {
			t.Errorf("the desktop lock that thread %d took is released on thread %d", owner, thread)
		}
		// SetThreadExecutionState answers 0 when it fails and the previous state otherwise.
		if previous, _, err := procSetThreadExecutionState.Call(esContinuous); previous == 0 {
			t.Errorf("the execution state of the holder of the desktop lock was not cleared: %v", err)
		}
		if err := sys.ReleaseMutex(lock); err != nil {
			t.Errorf("the desktop lock was not released: %v", err)
		}
		if err := sys.CloseHandle(lock); err != nil {
			t.Errorf("the desktop lock was not closed: %v", err)
		}
		runtime.UnlockOSThread()
	})
	// The thread requires the display and the system until the release, so neither the screen saver nor the lock of an idle session
	// starts during a run; a failed set fails the test, whose cleanup releases the lock.
	if previous, _, err := procSetThreadExecutionState.Call(awake); previous == 0 {
		t.Fatalf("the holder of the desktop lock did not require the display and the system: %v", err)
	}
}

// The execution states of SetThreadExecutionState (winbase.h): awake is the state that the holder of the desktop lock requires
// (docs/spec/verification.md#windows-desktop-lock).
const (
	esContinuous      = 0x80000000
	esSystemRequired  = 0x00000001
	esDisplayRequired = 0x00000002
	awake             = esContinuous | esDisplayRequired | esSystemRequired
)

var procSetThreadExecutionState = kernel32.NewProc("SetThreadExecutionState")

// The holder of the desktop lock requires the display and the system until its release, so neither the screen saver nor the lock of
// an idle session starts during a run. SetThreadExecutionState answers the state of the thread before the call, so a call with the
// state that the test expects reads that state and leaves it.
func TestTheHolderOfTheDesktopLockKeepsTheDisplayAndTheSystemAwake(t *testing.T) {
	// The execution state belongs to a thread, so the test keeps the thread of the hold until it read the state after the release,
	// which runs before this cleanup.
	runtime.LockOSThread()
	t.Cleanup(func() {
		defer runtime.UnlockOSThread()
		// silent: the answer is the previous state, which the comparison judges; a failure answers 0.
		if released, _, _ := procSetThreadExecutionState.Call(esContinuous); released != esContinuous {
			t.Errorf("the execution state after the desktop lock was released is %#x, not %#x", released, esContinuous)
		}
	})
	holdDesktop(t)
	// silent: the answer is the previous state, which the comparison judges; a failure answers 0.
	if held, _, _ := procSetThreadExecutionState.Call(awake); held != awake {
		t.Errorf("the execution state while the desktop lock is held is %#x, not %#x", held, awake)
	}
}

// testWindow creates a hidden top-level window on the thread of the test, which it locks until the end of the test, when the window is
// destroyed: a window belongs to the thread that created it.
func testWindow(t *testing.T) uintptr {
	t.Helper()
	runtime.LockOSThread()
	// The system registers the class STATIC for every process, so the test registers no class of its own.
	class, _ := sys.UTF16PtrFromString("STATIC")
	title, _ := sys.UTF16PtrFromString("soksak test window")
	window, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), uintptr(unsafe.Pointer(title)), wsOverlappedWindow,
		0, 0, 640, 480, 0, 0, 0, 0)
	if window == 0 {
		runtime.UnlockOSThread()
		t.Fatalf("the test window was not created: %v", err)
	}
	t.Cleanup(func() {
		destroyTestWindow(t, window)
		runtime.UnlockOSThread()
	})
	return window
}

// destroyTestWindow destroys a test window that still exists.
func destroyTestWindow(t *testing.T, window uintptr) {
	t.Helper()
	if exists, _, _ := procIsWindow.Call(window); exists == 0 {
		return
	}
	if destroyed, _, err := procDestroyWindow.Call(window); destroyed == 0 {
		t.Errorf("the test window was not destroyed: %v", err)
	}
}

// windowAttribute reads a 32-bit attribute of the desktop window manager of window.
func windowAttribute(t *testing.T, window uintptr, attribute uint32) int32 {
	t.Helper()
	var value int32
	if result, _, _ := procDwmGetWindowAttribute.Call(window, uintptr(attribute), uintptr(unsafe.Pointer(&value)), unsafe.Sizeof(value)); failedResult(result) {
		t.Fatal(resultError("DwmGetWindowAttribute", result))
	}
	return value
}

// contract: platform.windows.window.resize-animation-needs-no-process-setting
func TestTheInstantResizeChangesNothingForTheProcess(t *testing.T) {
	holdDesktop(t)
	if err := (implementation{}).InstantWindowResize(); err != nil {
		t.Fatal(err)
	}
}

// contract: platform.windows.window.preparation-turns-transitions-off
func TestThePreparationTurnsTheTransitionsOffBeforeTheFirstShow(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	if err := (implementation{}).PrepareWindow(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	if visible, _, _ := procIsWindowVisible.Call(window); visible != 0 {
		t.Fatal("the preparation showed the window")
	}
	// The desktop window manager accepts the attribute only from DwmSetWindowAttribute: DwmGetWindowAttribute refuses it with
	// E_INVALIDARG also after the set, so the accepted set is the state that the test reads.
	var value int32
	result, _, _ := procDwmGetWindowAttribute.Call(window, dwmwaTransitionsForceDisabled, uintptr(unsafe.Pointer(&value)), unsafe.Sizeof(value))
	if uint32(result) != eInvalidArg {
		t.Fatalf("DwmGetWindowAttribute(DWMWA_TRANSITIONS_FORCEDISABLED) answered HRESULT %#08x, want E_INVALIDARG", uint32(result))
	}
}

// contract: platform.windows.window.preparation-turns-transitions-off
func TestThePreparationOfAGoneWindowNamesTheHRESULT(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	destroyTestWindow(t, window)
	err := (implementation{}).PrepareWindow(platform.Window(window))
	if err == nil || !strings.HasPrefix(err.Error(), "window preparation: DwmSetWindowAttribute(DWMWA_TRANSITIONS_FORCEDISABLED): HRESULT 0x") {
		t.Fatalf("error %v, want the HRESULT of the attribute", err)
	}
}

// contract: platform.windows.webview.main-window-follows-the-appearance
func TestTheCaptionFollowsTheAppearance(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	for _, dark := range []bool{true, false} {
		if err := setDarkCaption(window, dark); err != nil {
			t.Fatal(err)
		}
		want := int32(0)
		if dark {
			want = 1
		}
		if got := windowAttribute(t, window, dwmwaUseImmersiveDarkMode); got != want {
			t.Fatalf("dark caption %d, want %d", got, want)
		}
	}
}

// contract: platform.windows.webview.main-window-follows-the-appearance
func TestTheCaptionOfAGoneWindowIsAnError(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	destroyTestWindow(t, window)
	if err := setDarkCaption(window, true); err == nil {
		t.Fatal("the caption of a destroyed window was set")
	}
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
func TestANewWindowIsCenteredInTheWorkArea(t *testing.T) {
	holdDesktop(t)
	x, y := centeredOrigin(rect{left: 100, top: 40, right: 2020, bottom: 1080}, 1200, 760)
	if x != 460 || y != 180 {
		t.Fatalf("origin %d, %d, want 460, 180", x, y)
	}
	// A window higher than the work area keeps its top edge in the work area, so its caption stays in reach.
	x, y = centeredOrigin(rect{left: 0, top: 0, right: 800, bottom: 600}, 1000, 900)
	if x != -100 || y != 0 {
		t.Fatalf("origin %d, %d, want -100, 0", x, y)
	}
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
func TestANewWindowTakesTheWorkAreaOfTheFrontWindow(t *testing.T) {
	holdDesktop(t)
	front := testWindow(t)
	// The front window is cloaked, so the test puts nothing on the screen while the window counts as shown.
	if err := setCloaked(front, true); err != nil {
		t.Fatal(err)
	}
	procShowWindow.Call(front, swShowNoActivate)
	window := testWindow(t)
	if err := (implementation{}).PlaceNewWindow(platform.Window(window)); err != nil {
		t.Fatal(err)
	}
	if visible, _, _ := procIsWindowVisible.Call(window); visible != 0 {
		t.Fatal("the placement showed the window")
	}
	work, err := workArea(placementMonitor(front))
	if err != nil {
		t.Fatal(err)
	}
	frame, err := windowRect(window)
	if err != nil {
		t.Fatal(err)
	}
	x, y := centeredOrigin(work, frame.right-frame.left, frame.bottom-frame.top)
	if frame.left != x || frame.top != y {
		t.Fatalf("window at %d, %d, want %d, %d in the work area %+v", frame.left, frame.top, x, y, work)
	}
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
func TestTheFrontWindowIsAShownWindowOfThisProcess(t *testing.T) {
	holdDesktop(t)
	front := testWindow(t)
	if err := setCloaked(front, true); err != nil {
		t.Fatal(err)
	}
	procShowWindow.Call(front, swShowNoActivate)
	hidden := testWindow(t)
	found, err := frontWindow(hidden)
	if err != nil {
		t.Fatal(err)
	}
	if found == 0 || found == hidden {
		t.Fatalf("front window %#x, want a shown window other than %#x", found, hidden)
	}
	if visible, _, _ := procIsWindowVisible.Call(found); visible == 0 {
		t.Fatalf("front window %#x is not shown", found)
	}
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
func TestACloakedWindowIsCloakedByTheApplication(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	if err := setCloaked(window, true); err != nil {
		t.Fatal(err)
	}
	if got := windowAttribute(t, window, dwmwaCloaked); got != dwmCloakedApp {
		t.Fatalf("cloaked %d, want %d", got, dwmCloakedApp)
	}
	if err := setCloaked(window, false); err != nil {
		t.Fatal(err)
	}
	if got := windowAttribute(t, window, dwmwaCloaked); got != 0 {
		t.Fatalf("cloaked %d, want 0", got)
	}
}

// transparentShownWindow is a test window that is shown on the screen fully transparent, so the window counts as on the screen while
// the test puts no visible picture there.
func transparentShownWindow(t *testing.T) uintptr {
	t.Helper()
	window := testWindow(t)
	style, _, _ := procGetWindowLongPtrW.Call(window, gwlExStyle)
	procSetWindowLongPtrW.Call(window, gwlExStyle, style|wsExLayered)
	if done, _, err := procSetLayeredWindowAttributes.Call(window, 0, 0, lwaAlpha); done == 0 {
		t.Fatalf("the test window was not made transparent: %v", err)
	}
	procShowWindow.Call(window, swShowNoActivate)
	return window
}

// contract: platform.windows.window.on-screen-is-shown-uncloaked-and-unminimized
func TestAWindowIsOnTheScreenWhileItShowsUncloaked(t *testing.T) {
	holdDesktop(t)
	hidden := testWindow(t)
	if shown, err := (implementation{}).WindowOnScreen(platform.Window(hidden)); err != nil || shown {
		t.Fatalf("a hidden window: on screen %v, %v", shown, err)
	}
	window := transparentShownWindow(t)
	if shown, err := (implementation{}).WindowOnScreen(platform.Window(window)); err != nil || !shown {
		t.Fatalf("a shown window: on screen %v, %v", shown, err)
	}
	if err := setCloaked(window, true); err != nil {
		t.Fatal(err)
	}
	if shown, err := (implementation{}).WindowOnScreen(platform.Window(window)); err != nil || shown {
		t.Fatalf("a cloaked window: on screen %v, %v", shown, err)
	}
	destroyTestWindow(t, window)
	if _, err := (implementation{}).WindowOnScreen(platform.Window(window)); err == nil || !strings.Contains(err.Error(), "is gone") {
		t.Fatalf("a destroyed window: error %v, want that it is gone", err)
	}
}

// contract: platform.windows.window.content-size-is-the-client-area-in-points
func TestTheContentSizeIsTheClientAreaInPoints(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	var client rect
	procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client)))
	scale, err := windowScale(window)
	if err != nil {
		t.Fatal(err)
	}
	width, height, err := (implementation{}).WindowContentSize(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	if width != float64(client.right)/scale || height != float64(client.bottom)/scale {
		t.Fatalf("content %vx%v, want %vx%v", width, height, float64(client.right)/scale, float64(client.bottom)/scale)
	}
	destroyTestWindow(t, window)
	if _, _, err := (implementation{}).WindowContentSize(platform.Window(window)); err == nil {
		t.Fatal("a destroyed window has a content size")
	}
}

// readFacts reads the facts of window in its two parts.
func readFacts(t *testing.T, window uintptr) map[string]any {
	t.Helper()
	read, err := (implementation{}).WindowFactsBegin(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	text, err := (implementation{}).WindowFactsFinish(read)
	if err != nil {
		t.Fatal(err)
	}
	var facts map[string]any
	if err := json.Unmarshal([]byte(text), &facts); err != nil {
		t.Fatal(err)
	}
	return facts
}

// contract: platform.windows.window.facts-read-the-window
func TestTheFactsReadTheFrameTheStatesAndTheOrderOfTheWindow(t *testing.T) {
	holdDesktop(t)
	window := transparentShownWindow(t)
	facts := readFacts(t, window)
	frame, err := windowRect(window)
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]any{"x": float64(frame.left), "y": float64(frame.top), "width": float64(frame.right - frame.left), "height": float64(frame.bottom - frame.top)}
	if !reflect.DeepEqual(facts["frame"], want) {
		t.Fatalf("frame %v, want %v", facts["frame"], want)
	}
	width, height, err := contentSize(window)
	if err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(facts["content"], map[string]any{"width": width, "height": height}) {
		t.Fatalf("content %v, want %vx%v", facts["content"], width, height)
	}
	order, ok := facts["order"].(map[string]any)
	if !ok || order["count"].(float64) < 1 || order["index"].(float64) >= order["count"].(float64) {
		t.Fatalf("order %v, want the place of a window on the screen", facts["order"])
	}
	if facts["occluded"] != false || facts["display"] == nil || facts["sheet"] != nil || facts["cursor"] != nil {
		t.Fatalf("facts %v, want a window on the screen without sheet and cursor", facts)
	}
	if !reflect.DeepEqual(facts["activationObservation"], map[string]any{"registered": false, "count": "0"}) {
		t.Fatalf("activation observation %v", facts["activationObservation"])
	}
	if webviews := facts["webviews"].([]any); len(webviews) != 0 || facts["appDomWebviews"] != float64(0) {
		t.Fatalf("webviews %v of a window without a main web view", webviews)
	}
	if facts["zoomed"] != false || facts["children"] != float64(0) {
		t.Fatalf("zoomed %v, children %v", facts["zoomed"], facts["children"])
	}
	// A window without a main web view has no page process.
	if facts["pageProcess"] != float64(0) {
		t.Fatalf("page process %v of a window without a main web view, want 0", facts["pageProcess"])
	}
	// No surface host holds the focus of a Windows window.
	if responder, _ := facts["responder"].(map[string]any); responder["surface"] != float64(0) {
		t.Fatalf("responder %v, want the surface 0", facts["responder"])
	}
}

// contract: platform.windows.window.facts-read-the-window
func TestAWindowOffTheScreenHasNoOrder(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	facts := readFacts(t, window)
	if facts["order"] != nil || facts["occluded"] != true {
		t.Fatalf("order %v, occluded %v of a hidden window", facts["order"], facts["occluded"])
	}
	destroyTestWindow(t, window)
	if _, err := (implementation{}).WindowFactsBegin(platform.Window(window)); err == nil || !strings.Contains(err.Error(), "is gone") {
		t.Fatalf("error %v, want that the window is gone", err)
	}
	if _, err := (implementation{}).WindowFactsFinish(platform.WindowFactsRead{}); err == nil {
		t.Fatal("a read without facts finished")
	}
}

// A screen saver, the lock screen or a secure desktop takes the input from the desktop of the logon, and while it does GetCursorPos
// refuses the position with E_ACCESSDENIED on every thread of that desktop. No test switches the input desktop, so the test gives the
// reader of the facts the refusal and the desktops that it reads: the pointer is unknown with the input desktop that took the input,
// and a refusal on the desktop of the window stays an error.
// contract: platform.windows.window.pointer-unknown-while-another-desktop-takes-the-input
func TestThePointerIsUnknownWhileAnotherDesktopTakesTheInput(t *testing.T) {
	denied := sys.ERROR_ACCESS_DENIED
	own := desktopName{name: "Default"}
	for _, c := range []struct {
		own, input desktopName
		want       map[string]any
		failure    string
	}{
		{own, desktopName{name: "Screen-saver"},
			map[string]any{"unknown": `the input desktop is "Screen-saver", not "Default", the desktop of the window`}, ""},
		{own, desktopName{err: errors.New("OpenInputDesktop: Access is denied.")},
			map[string]any{"unknown": `the input desktop is one that this user cannot open (OpenInputDesktop: Access is denied.), not "Default", the desktop of the window`}, ""},
		{own, desktopName{name: "Default"}, nil, "pointer: Access is denied."},
		{desktopName{err: errors.New("GetThreadDesktop: The handle is invalid.")}, desktopName{name: "Screen-saver"}, nil,
			"pointer: Access is denied.; the desktop of the window: GetThreadDesktop: The handle is invalid."},
	} {
		got, err := refusedPointer(denied, c.own, c.input)
		failure := ""
		if err != nil {
			failure = err.Error()
		}
		if !reflect.DeepEqual(got, c.want) || failure != c.failure {
			t.Errorf("own %+v, input %+v: %v, %q; want %v, %q", c.own, c.input, got, failure, c.want, c.failure)
		}
	}
}

// contract: platform.windows.observation.occlusion-follows-show-cloak-and-destruction
func TestTheOcclusionObservationFollowsTheShowAndTheCloakOfTheWindow(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	var states []bool
	ended := 0
	if err := ObserveWindowOcclusion(platform.Window(window), func(shown bool) { states = append(states, shown) }, func() { ended++ }); err != nil {
		t.Fatal(err)
	}
	style, _, _ := procGetWindowLongPtrW.Call(window, gwlExStyle)
	procSetWindowLongPtrW.Call(window, gwlExStyle, style|wsExLayered)
	if done, _, err := procSetLayeredWindowAttributes.Call(window, 0, 0, lwaAlpha); done == 0 {
		t.Fatalf("the test window was not made transparent: %v", err)
	}
	procShowWindow.Call(window, swShowNoActivate)
	if !runMessagesUntil(func() bool { return reflect.DeepEqual(states, []bool{true}) }) {
		t.Fatalf("states %v after the show, want [true]", states)
	}
	if err := setCloaked(window, true); err != nil {
		t.Fatal(err)
	}
	if !runMessagesUntil(func() bool { return reflect.DeepEqual(states, []bool{true, false}) }) {
		t.Fatalf("states %v after the cloak, want [true false]", states)
	}
	destroyTestWindow(t, window)
	if !runMessagesUntil(func() bool { return ended == 1 && occlusions[window] == nil }) {
		t.Fatalf("the observation outlived its window: %d ends", ended)
	}
}

// contract: platform.windows.observation.occlusion-follows-show-cloak-and-destruction
func TestAGoneWindowHasNoOcclusionObservation(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	destroyTestWindow(t, window)
	want := fmt.Sprintf("window occlusion: the window %#x is gone", window)
	if err := ObserveWindowOcclusion(platform.Window(window), func(bool) {}, func() {}); err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
}

// The hooks run out of context, so the hide of a window can arrive after the window is gone; that event ends the observation without
// a change and without a failure.
// contract: platform.windows.observation.occlusion-follows-show-cloak-and-destruction
func TestAnEventOfAGoneWindowEndsItsOcclusionObservation(t *testing.T) {
	holdDesktop(t)
	window := testWindow(t)
	var states []bool
	ended := 0
	if err := ObserveWindowOcclusion(platform.Window(window), func(shown bool) { states = append(states, shown) }, func() { ended++ }); err != nil {
		t.Fatal(err)
	}
	destroyTestWindow(t, window)
	occlusionChanged(eventObjectHide, window)
	if ended != 1 || occlusions[window] != nil || len(states) != 0 {
		t.Fatalf("%d ends, observation %v, states %v after an event of the gone window", ended, occlusions[window], states)
	}
}

// contract: platform.windows.window.screens-are-the-monitors
func TestTheScreensAreTheMonitorsWithTheirWorkAreasAndScales(t *testing.T) {
	holdDesktop(t)
	window := transparentShownWindow(t)
	text, err := (implementation{}).Screens()
	if err != nil {
		t.Fatal(err)
	}
	var screens []struct {
		X, Y, Width, Height, Scale float64
		Visible                    struct{ X, Y, Width, Height float64 }
	}
	if err := json.Unmarshal([]byte(text), &screens); err != nil {
		t.Fatalf("the displays %s: %v", text, err)
	}
	// default: GetSystemMetrics answers the count of the monitors of the desktop.
	if count, _, _ := procGetSystemMetrics.Call(80); len(screens) != int(count) { // SM_CMONITORS
		t.Fatalf("%d displays, want the %d monitors: %s", len(screens), count, text)
	}
	for _, screen := range screens {
		visible := screen.Visible
		if screen.Width <= 0 || screen.Height <= 0 || screen.Scale < 1 || visible.X < screen.X || visible.Y < screen.Y ||
			visible.X+visible.Width > screen.X+screen.Width || visible.Y+visible.Height > screen.Y+screen.Height {
			t.Fatalf("the display %+v is no monitor with its work area inside it and a scale of at least 1", screen)
		}
	}
	display, ok := readFacts(t, window)["display"].(float64)
	if !ok || int(display) >= len(screens) {
		t.Fatalf("the window is on the display %v of %d", display, len(screens))
	}
	screen := screens[int(display)]
	frame, err := windowRect(window)
	if err != nil {
		t.Fatal(err)
	}
	centerX, centerY := float64(frame.left+frame.right)/2, float64(frame.top+frame.bottom)/2
	if centerX < screen.X || centerX >= screen.X+screen.Width || centerY < screen.Y || centerY >= screen.Y+screen.Height {
		t.Fatalf("the display %+v of the window does not hold the frame %+v", screen, frame)
	}
	scale, err := windowScale(window)
	if err != nil {
		t.Fatal(err)
	}
	if screen.Scale != scale {
		t.Fatalf("the display of the window has the scale %v, want the scale %v of the window", screen.Scale, scale)
	}
}

// contract: platform.windows.window.refresh-rate-is-the-rate-of-the-facts
func TestTheRefreshRateOfAWindowIsTheRateOfItsFacts(t *testing.T) {
	holdDesktop(t)
	window := transparentShownWindow(t)
	rate, err := (implementation{}).WindowRefreshRate(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	facts := readFacts(t, window)
	var got any
	if rate != nil {
		got = float64(*rate)
	}
	if got != facts["refreshRate"] {
		t.Fatalf("the refresh rate %v, want the rate %v of the facts", got, facts["refreshRate"])
	}
	destroyTestWindow(t, window)
	if rate, err := (implementation{}).WindowRefreshRate(platform.Window(window)); rate != nil || err != nil {
		t.Fatalf("a destroyed window has the refresh rate %v (%v), want none", rate, err)
	}
}

// contract: platform.windows.window.color-space-is-the-icc-profile-of-the-monitor
func TestTheColorSpaceOfAWindowIsTheICCProfileOfItsMonitor(t *testing.T) {
	holdDesktop(t)
	window := transparentShownWindow(t)
	text, err := (implementation{}).WindowColorSpace(platform.Window(window))
	if err != nil {
		t.Fatal(err)
	}
	var space struct {
		Name      *string `json:"name"`
		ICCSHA256 *string `json:"iccSHA256"`
	}
	if err := json.Unmarshal([]byte(text), &space); err != nil {
		t.Fatalf("the color space %s: %v", text, err)
	}
	if space.Name == nil || *space.Name == "" || space.ICCSHA256 == nil || !regexp.MustCompile(`^[0-9a-f]{64}$`).MatchString(*space.ICCSHA256) {
		t.Fatalf("the color space %s, want the description and the lowercase SHA-256 of a profile", text)
	}
	destroyTestWindow(t, window)
	if text, err := (implementation{}).WindowColorSpace(platform.Window(window)); err == nil {
		t.Fatalf("a destroyed window has the color space %s", text)
	}
}

// mlucProfile is the bytes of an ICC profile of version 4 whose desc tag of the type mluc holds a record of each language, country
// and text, in their order.
func mlucProfile(records ...[3]string) []byte {
	big := binary.BigEndian
	texts := make([][]uint16, len(records))
	tag := []byte("mluc\x00\x00\x00\x00")
	tag = big.AppendUint32(tag, uint32(len(records)))
	tag = big.AppendUint32(tag, 12)
	offset := 16 + 12*len(records)
	for index, record := range records {
		texts[index] = utf16.Encode([]rune(record[2]))
		tag = append(tag, record[0]+record[1]...)
		tag = big.AppendUint32(tag, uint32(2*len(texts[index])))
		tag = big.AppendUint32(tag, uint32(offset))
		offset += 2 * len(texts[index])
	}
	for _, text := range texts {
		for _, unit := range text {
			tag = big.AppendUint16(tag, unit)
		}
	}
	profile := make([]byte, 128)
	profile = big.AppendUint32(profile, 1)
	profile = append(profile, "desc"...)
	profile = big.AppendUint32(profile, 144)
	profile = big.AppendUint32(profile, uint32(len(tag)))
	return append(profile, tag...)
}

// contract: platform.windows.window.color-space-is-the-icc-profile-of-the-monitor
func TestTheNameOfAColorSpaceIsTheDescriptionOfItsProfile(t *testing.T) {
	// Windows installs the sRGB profile of version 2 with every system, the profile of a monitor that no profile was given.
	srgb, err := os.ReadFile(os.Getenv("SystemRoot") + `\System32\spool\drivers\color\sRGB Color Space Profile.icm`)
	if err != nil {
		t.Fatal(err)
	}
	for _, each := range []struct {
		profile []byte
		want    string
	}{
		{srgb, "sRGB IEC61966-2.1"},
		{mlucProfile([3]string{"de", "DE", "Farbraum"}, [3]string{"en", "US", "Color space"}), "Color space"},
		{mlucProfile([3]string{"de", "DE", "Farbraum"}, [3]string{"fr", "FR", "Espace"}), "Farbraum"},
	} {
		if name, err := profileDescription(each.profile); err != nil || name != each.want {
			t.Fatalf("the description %q (%v), want %q", name, err, each.want)
		}
	}
	if name, err := profileDescription(srgb[:128]); err == nil {
		t.Fatalf("a profile without a tag table has the description %q", name)
	}
}
