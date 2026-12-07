//go:build windows

package windows

import (
	"fmt"
	"runtime"
	"strings"
	"sync"
	"syscall"
	"testing"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	sys "golang.org/x/sys/windows"
)

var (
	procShowWindowAsync = user32.NewProc("ShowWindowAsync")
	procGetShellWindow  = user32.NewProc("GetShellWindow")
)

const (
	swMinimize     = 6
	swRestore      = 9
	wsOverlapped   = 0x00CF0000 // WS_OVERLAPPEDWINDOW
	wsVisible      = 0x10000000
	recordWaitTime = 5 * time.Second
)

// nativeRecord is one event that the platform code recorded through platform.RecordNative.
type nativeRecord struct {
	level, event string
	fields       map[string]any
}

// nativeRecords holds the native events of the test binary; the observers record them on the UI thread.
var nativeRecords = struct {
	sync.Mutex
	all     []nativeRecord
	changed chan struct{}
}{changed: make(chan struct{})}

var captureNativeRecords = sync.OnceFunc(func() {
	platform.RecordNative = func(level, event string, fields map[string]any) {
		nativeRecords.Lock()
		defer nativeRecords.Unlock()
		nativeRecords.all = append(nativeRecords.all, nativeRecord{level, event, fields})
		close(nativeRecords.changed)
		nativeRecords.changed = make(chan struct{})
	}
})

// waitRecord waits until a record after the first `from` records matches, and returns its index.
func waitRecord(t *testing.T, from int, what string, match func(nativeRecord) bool) int {
	t.Helper()
	deadline := time.After(recordWaitTime)
	for {
		nativeRecords.Lock()
		for index := from; index < len(nativeRecords.all); index++ {
			if match(nativeRecords.all[index]) {
				nativeRecords.Unlock()
				return index
			}
		}
		changed := nativeRecords.changed
		nativeRecords.Unlock()
		select {
		case <-changed:
		case <-deadline:
			nativeRecords.Lock()
			defer nativeRecords.Unlock()
			t.Fatalf("no record %s after record %d; records: %v", what, from, nativeRecords.all)
		}
	}
}

// recordCount is the number of records so far.
func recordCount() int {
	nativeRecords.Lock()
	defer nativeRecords.Unlock()
	return len(nativeRecords.all)
}

// windowRecord matches the record of event for window.
func windowRecord(event string, window uintptr) func(nativeRecord) bool {
	return func(record nativeRecord) bool {
		number, isNumber := record.fields["window"].(uint64)
		return record.event == event && isNumber && uintptr(number) == window
	}
}

// startTestUIThread runs the UI thread of the tasks on a thread of its own with a message loop, as the framework runs it.
var startTestUIThread = sync.OnceValue(func() error {
	started := make(chan error, 1)
	routine.Go("test-ui-thread", func() {
		runtime.LockOSThread()
		if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil {
			started <- fmt.Errorf("COM: %w", err)
			return
		}
		if err := startUIThread(); err != nil {
			started <- err
			return
		}
		started <- nil
		for {
			var message windowMessage
			if got, _, _ := procGetMessageW.Call(uintptr(unsafe.Pointer(&message)), 0, 0, 0); int32(got) <= 0 {
				return
			}
			procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message)))
		}
	})
	return <-started
})

// onUI runs task on the UI thread and waits for it.
func onUI(t *testing.T, task func()) {
	t.Helper()
	done := make(chan struct{})
	if err := post(func() { defer close(done); task() }); err != nil {
		t.Fatal(err)
	}
	select {
	case <-done:
	case <-time.After(recordWaitTime):
		t.Fatal("the UI task did not run")
	}
	// A task reports its failures with t.Error, because only the goroutine of the test may stop it.
	if t.Failed() {
		t.FailNow()
	}
}

// observeOnTestThread starts the UI thread of the test and installs the activity observers on it.
func observeOnTestThread(t *testing.T) {
	t.Helper()
	captureNativeRecords()
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).ObserveActivity(); err != nil {
		t.Fatal(err)
	}
	// The installation is a task of the UI thread, so a later task runs after it.
	onUI(t, func() {})
}

var shownTestWindowClass = sync.OnceValue(func() error {
	name, _ := sys.UTF16PtrFromString("soksak-activity-test")
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return err
	}
	class := windowClass{instance: instance, proc: procDefWindowProcW.Addr(), className: name}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return err
	}
	return nil
})

// shownTestWindow creates a shown top-level window of the UI thread. Call it on the UI thread, which reports a failure with t.Errorf.
// The show leaves the foreground where it was: a window that its creation activated would add the records of that activation, which
// the observers record after the creation returned, among the records that a test waits for.
func shownTestWindow(t *testing.T) uintptr {
	if err := shownTestWindowClass(); err != nil {
		t.Errorf("test window class: %v", err)
		return 0
	}
	name, _ := sys.UTF16PtrFromString("soksak-activity-test")
	instance, _, _ := procGetModuleHandleW.Call(0)
	window, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(name)), uintptr(unsafe.Pointer(name)), wsOverlapped,
		100, 100, 300, 200, 0, 0, instance, 0)
	if window == 0 {
		t.Errorf("test window: %v", err)
		return 0
	}
	// ShowWindow answers whether the window was visible before, which a new window was not, and sets no error.
	_, _, _ = procShowWindow.Call(window, swShowNoActivate)
	t.Cleanup(func() { onUI(t, func() { procDestroyWindow.Call(window) }) })
	return window
}

// bringToFront makes window the foreground window as a person does, and returns once the observers recorded it as the key window
// when it is a window of this process. The system gives the foreground to the window that a person presses, and lets the process
// that is in front give it to another window (SetForegroundWindow); it refuses SetForegroundWindow to any other process, such as a
// test process that a shell in the background started. So while another process is in front, a window of this process is pressed
// through the input of the system, as diagnostics.input.person presses; while this process is in front, it sets the foreground.
// Call it on the goroutine of the test, so the UI thread handles the press.
func bringToFront(t *testing.T, window uintptr) {
	t.Helper()
	own := sys.GetCurrentProcessId()
	// default: GetForegroundWindow answers 0 when no window is in front and sets no error, and 0 belongs to no process.
	front, _, _ := procGetForegroundWindow.Call()
	if windowProcess(front) == own {
		// SetForegroundWindow answers whether it set the foreground and sets no error, so its answer is the whole condition.
		if set, _, _ := procSetForegroundWindow.Call(window); set == 0 {
			t.Fatalf("the system refused the foreground to the window %#x while the window %#x of this process is in front", window, front)
		}
		return
	}
	if windowProcess(window) != own {
		t.Fatalf("the window %#x of another process takes the foreground only while this process is in front, and the window %#x of process %d is in front",
			window, front, windowProcess(front))
	}
	from := recordCount()
	placeInBand(t, window, hwndTopmost)
	point := windowCenter(t, window)
	// default: WindowFromPoint answers 0 for a point without a window, which is no root of the window, and GetAncestor of 0 answers 0.
	hit, _, _ := procWindowFromPoint.Call(uintptr(uint32(point[0])) | uintptr(uint32(point[1]))<<32)
	under, _, _ := procGetAncestor.Call(hit, gaRoot)
	if under != window {
		placeInBand(t, window, hwndNoTopmost)
		t.Fatalf("the window %#x covers the point %v of the window %#x, so a press does not reach it", under, point, window)
	}
	var cursor [2]int32
	if got, _, err := procGetCursorPos.Call(uintptr(unsafe.Pointer(&cursor))); got == 0 {
		t.Fatalf("the place of the cursor: %v", err)
	}
	sendPerson(t, true, point)
	// The cursor goes back where it was, so the press leaves the desktop as it found it.
	sendPerson(t, false, cursor)
	waitRecord(t, from, "key of the pressed window", windowRecord("native.window.key", window))
	placeInBand(t, window, hwndNoTopmost)
}

// The bands of SetWindowPos: HWND_TOPMOST above every window that is not topmost, and HWND_NOTOPMOST back among them.
const (
	hwndTopmost   = ^uintptr(0) // HWND_TOPMOST, (HWND)-1
	hwndNoTopmost = ^uintptr(1) // HWND_NOTOPMOST, (HWND)-2
)

// placeInBand places window first among the windows of band, so a press reaches a window in the topmost band.
func placeInBand(t *testing.T, window, band uintptr) {
	t.Helper()
	if placed, _, err := procSetWindowPos.Call(window, band, 0, 0, 0, 0, swpNoMove|swpNoSize|swpNoActivate); placed == 0 {
		t.Fatalf("the window %#x was not placed in its band: %v", window, err)
	}
}

// windowCenter is the centre of the client area of window on the screen.
func windowCenter(t *testing.T, window uintptr) [2]int32 {
	t.Helper()
	var client rect
	if got, _, err := procGetClientRect.Call(window, uintptr(unsafe.Pointer(&client))); got == 0 {
		t.Fatalf("the client area of the window %#x: %v", window, err)
	}
	point := [2]int32{client.right / 2, client.bottom / 2}
	if got, _, err := procClientToScreen.Call(window, uintptr(unsafe.Pointer(&point))); got == 0 {
		t.Fatalf("the client area of the window %#x has no place on the screen: %v", window, err)
	}
	return point
}

// personPressInput is INPUT with MOUSEINPUT in its union, which the alignment of its dwExtraInfo places at offset 8.
type personPressInput struct {
	kind      uint32
	_         uint32
	dx, dy    int32
	mouseData uint32
	flags     uint32
	time      uint32
	extra     uintptr
}

// sendPerson sends the press or the move of a person at point through the input of the system: a move of the pointer to the point in
// absolute coordinates of the virtual desktop and, for a press, the down and the up of the left button there, as
// diagnostics.input.person sends them. The person input is a file of the diagnostic builds, and this test runs in every build, so
// it builds the inputs.
func sendPerson(t *testing.T, press bool, point [2]int32) {
	t.Helper()
	metric := func(index uintptr) int32 {
		// default: GetSystemMetrics answers 0 when it fails and sets no error; a size of 0 fails the test below.
		value, _, _ := procGetSystemMetrics.Call(index)
		return int32(value)
	}
	left, top, width, height := metric(76), metric(77), metric(78), metric(79) // SM_XVIRTUALSCREEN .. SM_CYVIRTUALSCREEN
	if width <= 0 || height <= 0 {
		t.Fatal("the virtual desktop has no size")
	}
	// The system maps the coordinate n to the pixel n * length / 65536, rounded down, so the pixel takes the quotient rounded up.
	absolute := func(offset, length int32) int32 {
		return int32(min(max((int64(offset)*65536+int64(length)-1)/int64(length), 0), 65535))
	}
	const place = 0x0001 | 0x4000 | 0x8000 // MOUSEEVENTF_MOVE | MOUSEEVENTF_VIRTUALDESK | MOUSEEVENTF_ABSOLUTE
	flags := []uint32{place}
	if press {
		flags = append(flags, place|0x0002, place|0x0004) // MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP
	}
	inputs := make([]personPressInput, len(flags))
	for i, each := range flags {
		inputs[i] = personPressInput{kind: 0, dx: absolute(point[0]-left, width), dy: absolute(point[1]-top, height), flags: each} // INPUT_MOUSE
	}
	sent, _, err := procSendInput.Call(uintptr(len(inputs)), uintptr(unsafe.Pointer(&inputs[0])), unsafe.Sizeof(inputs[0]))
	if int(sent) != len(inputs) {
		t.Fatalf("SendInput inserted %d of the %d inputs of the person: %v", sent, len(inputs), err)
	}
}

// contract: platform.windows.activity.registrations-are-recorded
func TestEveryObserverOfTheActivityRecordsItsRegistration(t *testing.T) {
	holdDesktop(t)
	observeOnTestThread(t)
	for _, want := range []struct{ source, kind, target string }{
		{"activity.window_focus", "win_event_hook", "EVENT_SYSTEM_FOREGROUND"},
		{"activity.window_state", "win_event_hook", "EVENT_SYSTEM_MINIMIZESTART..EVENT_SYSTEM_MINIMIZEEND"},
		{"activity.screen", "window_message", "WM_DISPLAYCHANGE"},
		{"activity.screen", "window_message", "WM_SETTINGCHANGE SPI_SETWORKAREA"},
		{"activity.input_source", "tsf_sink", "ITfInputProcessorProfileActivationSink"},
	} {
		waitRecord(t, 0, fmt.Sprintf("registered %v", want), func(record nativeRecord) bool {
			return record.event == "native.observe.registered" && record.level == "info" && record.fields["source"] == want.source &&
				record.fields["kind"] == want.kind && record.fields["target"] == want.target && record.fields["mode"] == "stored"
		})
	}
	before := recordCount()
	if err := (implementation{}).ObserveActivity(); err != nil {
		t.Fatal(err)
	}
	onUI(t, func() {})
	nativeRecords.Lock()
	defer nativeRecords.Unlock()
	for _, record := range nativeRecords.all[before:] {
		if record.event == "native.observe.registered" || record.event == "native.observe.failed" {
			t.Fatalf("a second installation recorded %v", record)
		}
	}
	for _, record := range nativeRecords.all {
		if record.event == "native.observe.failed" {
			t.Fatalf("a registration failed: %v", record)
		}
	}
}

// contract: platform.windows.activity.foreground-records-the-application-and-its-windows
func TestTheForegroundRecordsTheApplicationAndItsWindows(t *testing.T) {
	holdDesktop(t)
	observeOnTestThread(t)
	var first, second, shell uintptr
	onUI(t, func() {
		first, second = shownTestWindow(t), shownTestWindow(t)
		// GetShellWindow returns the window of the shell, or 0 when there is none, which the check below reads.
		window, _, _ := procGetShellWindow.Call()
		shell = window
	})
	if shell == 0 {
		t.Fatal("no shell window to give the foreground to")
	}
	var shellProcess uint32
	if _, err := sys.GetWindowThreadProcessId(sys.HWND(shell), &shellProcess); err != nil {
		t.Fatal(err)
	}

	// Another process takes the foreground, so the application resigns active with that process in front.
	from := recordCount()
	bringToFront(t, first)
	waitRecord(t, from, "key of the first window", windowRecord("native.window.key", first))
	from = recordCount()
	bringToFront(t, shell)
	waitRecord(t, from, "resign key of the first window", windowRecord("native.window.resign_key", first))
	waitRecord(t, from, "deactivation", func(record nativeRecord) bool {
		return record.event == "native.app.deactivated" && record.fields["frontmost_pid"] == uint64(shellProcess) &&
			record.fields["frontmost_bundle"] == nil
	})

	// A window of the application takes the foreground back: the application activates with the process that was in front.
	from = recordCount()
	bringToFront(t, second)
	activated := waitRecord(t, from, "activation", func(record nativeRecord) bool {
		return record.event == "native.app.activated" && record.fields["previous_pid"] == uint64(shellProcess) &&
			record.fields["previous_bundle"] == ""
	})
	key := waitRecord(t, from, "key of the second window", windowRecord("native.window.key", second))
	if key < activated {
		t.Fatalf("the key of the window (%d) came before the activation of the application (%d)", key, activated)
	}
	nativeRecords.Lock()
	keyRecord := nativeRecords.all[key]
	nativeRecords.Unlock()
	if keyRecord.fields["first_responder"] != "soksak-activity-test" {
		t.Fatalf("the focus of the key window is %v, want its class", keyRecord.fields["first_responder"])
	}

	// A move between two windows of the application changes the key window and not the active state.
	from = recordCount()
	bringToFront(t, first)
	waitRecord(t, from, "resign key of the second window", windowRecord("native.window.resign_key", second))
	waitRecord(t, from, "key of the first window again", windowRecord("native.window.key", first))
	onUI(t, func() {})
	nativeRecords.Lock()
	for _, record := range nativeRecords.all[from:] {
		if record.event == "native.app.activated" || record.event == "native.app.deactivated" {
			nativeRecords.Unlock()
			t.Fatalf("a move between windows of the application recorded %v", record)
		}
	}
	nativeRecords.Unlock()
}

// contract: platform.windows.activity.minimize-and-restore-are-recorded
func TestTheMinimizeAndTheRestoreOfAWindowAreRecorded(t *testing.T) {
	holdDesktop(t)
	observeOnTestThread(t)
	var window uintptr
	onUI(t, func() { window = shownTestWindow(t) })
	from := recordCount()
	onUI(t, func() { procShowWindowAsync.Call(window, swMinimize) })
	waitRecord(t, from, "miniaturized", windowRecord("native.window.miniaturized", window))
	from = recordCount()
	onUI(t, func() { procShowWindowAsync.Call(window, swRestore) })
	waitRecord(t, from, "deminiaturized", windowRecord("native.window.deminiaturized", window))
}

// contract: platform.windows.activity.screen-window-receives-broadcasts-and-is-listed-nowhere
func TestTheScreenWindowReceivesTheBroadcastsAndIsListedNowhere(t *testing.T) {
	holdDesktop(t)
	observeOnTestThread(t)
	var window uintptr
	onUI(t, func() { window = activity.screenWindow })
	if window == 0 {
		t.Fatal("no window receives the broadcasts of the system")
	}
	if visible, _, _ := procIsWindowVisible.Call(window); visible != 0 {
		t.Fatal("the window of the broadcasts is visible")
	}
	if style, _, _ := procGetWindowLongPtrW.Call(window, gwlExStyle); style&wsExToolWindow == 0 {
		t.Fatalf("the window of the broadcasts has the extended style %#x without WS_EX_TOOLWINDOW", style)
	}
	// A broadcast is delivered to each top-level window, which EnumWindows lists; a message-only window is not one.
	listed := false
	enumerate := func(each uintptr, _ uintptr) uintptr {
		if each == window {
			listed = true
		}
		return 1
	}
	if err := sys.EnumWindows(syscall.NewCallback(enumerate), nil); err != nil {
		t.Fatal(err)
	}
	if !listed {
		t.Fatal("the window of the broadcasts is not a top-level window")
	}
	for _, message := range []struct {
		name           string
		message, param uintptr
		recorded       bool
	}{
		{"WM_DISPLAYCHANGE", wmDisplayChange, 32, true},
		{"WM_SETTINGCHANGE SPI_SETWORKAREA", wmSettingChange, spiSetWorkArea, true},
		{"WM_SETTINGCHANGE of another setting", wmSettingChange, 0x0059, false},
	} {
		from := recordCount()
		onUI(t, func() { procSendMessageW.Call(window, message.message, message.param, 0) })
		nativeRecords.Lock()
		recorded := 0
		for _, record := range nativeRecords.all[from:] {
			if record.event == "native.screen.changed" {
				recorded++
			}
		}
		nativeRecords.Unlock()
		if recorded != map[bool]int{true: 1, false: 0}[message.recorded] {
			t.Fatalf("%s recorded native.screen.changed %d times", message.name, recorded)
		}
	}
}

// contract: platform.windows.activity.keyboard-layout-change-is-recorded
func TestTheChangeOfTheKeyboardLayoutIsRecorded(t *testing.T) {
	holdDesktop(t)
	observeOnTestThread(t)
	// TSF reports the profiles of a thread whose window has the focus.
	var window uintptr
	onUI(t, func() { window = shownTestWindow(t) })
	bringToFront(t, window)
	waitRecord(t, 0, "key of the window", windowRecord("native.window.key", window))
	onUI(t, func() {})
	var manager uintptr
	var active inputProfile
	onUI(t, func() {
		manager = profileManager(t)
		if result := comCall(manager, profileManagerGetActiveProfile, uintptr(unsafe.Pointer(&categoryKeyboard)), uintptr(unsafe.Pointer(&active))); failedResult(result) {
			t.Error(resultError("GetActiveProfile", result))
		}
	})
	t.Cleanup(func() { onUI(t, func() { comCall(manager, slotRelease) }) })
	// The keyboard profile of the thread is deactivated and activated again through TSF, as the language switch of the taskbar
	// changes it, so the test changes no profile that the user enabled. After the deactivation the thread has no input language
	// of that profile, so the activation does not require one.
	from := recordCount()
	onUI(t, func() {
		profile := []uintptr{uintptr(active.profileType), uintptr(active.language), uintptr(unsafe.Pointer(&active.class)),
			uintptr(unsafe.Pointer(&active.profile)), active.layout}
		if result := comCall(manager, profileManagerDeactivateProfile, append(profile, 0)...); failedResult(result) {
			t.Error(resultError("DeactivateProfile", result))
			return
		}
		if result := comCall(manager, profileManagerActivateProfile, append(profile, profileAnyInputLanguage)...); failedResult(result) {
			t.Error(resultError("ActivateProfile", result))
		}
	})
	waitRecord(t, from, "input source change", func(record nativeRecord) bool {
		return record.event == "native.input.source_changed" && len(record.fields) == 0
	})
}

// inputProfile is TF_INPUTPROCESSORPROFILE.
type inputProfile struct {
	profileType           uint32
	language              uint16
	class, profile, catID sys.GUID
	substitute            uintptr
	capabilities          uint32
	layout                uintptr
	flags                 uint32
}

const (
	profileManagerActivateProfile   = 3
	profileManagerDeactivateProfile = 4
	profileAnyInputLanguage         = 0x4 // TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE
	profileManagerGetActiveProfile  = 10
)

var (
	clsidProfiles     = sys.GUID{Data1: 0x33c53a50, Data2: 0xf456, Data3: 0x4884, Data4: [8]byte{0xb0, 0x49, 0x85, 0xfd, 0x64, 0x3e, 0xcf, 0xed}}
	iidProfileManager = sys.GUID{Data1: 0x71c6e74c, Data2: 0x0f28, Data3: 0x11d8, Data4: [8]byte{0xa8, 0x2a, 0x00, 0x06, 0x5b, 0x84, 0x43, 0x5c}}
	categoryKeyboard  = sys.GUID{Data1: 0x34745c63, Data2: 0xb2f0, Data3: 0x4784, Data4: [8]byte{0x8b, 0x67, 0x5e, 0x12, 0xc8, 0x70, 0x1a, 0x31}}
)

// profileManager is the ITfInputProcessorProfileMgr of TSF. Call it on the UI thread.
func profileManager(t *testing.T) uintptr {
	var manager uintptr
	result, _, _ := procCoCreateInstance.Call(uintptr(unsafe.Pointer(&clsidProfiles)), 0, classContextInProcess,
		uintptr(unsafe.Pointer(&iidProfileManager)), uintptr(unsafe.Pointer(&manager)))
	if failedResult(result) {
		t.Error(resultError("the TSF profile manager", result))
	}
	return manager
}

// A focus whose class cannot be read, as a window that is gone, gives the empty class and is recorded as a failure of the activity in
// the records of the native layer.
// contract: platform.windows.activity.unreadable-focus-is-recorded
func TestAFocusWhoseClassCannotBeReadIsRecorded(t *testing.T) {
	holdDesktop(t)
	captureNativeRecords()
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	var gone uintptr
	onUI(t, func() {
		gone = shownTestWindow(t)
		procDestroyWindow.Call(gone)
	})
	from := recordCount()
	if class := classOfFocus(gone); class != "" {
		t.Fatalf("the class of a window that is gone is %q", class)
	}
	prefix := fmt.Sprintf("the class of the focus %#x cannot be read: ", gone)
	nativeRecords.Lock()
	var records []string
	for _, record := range nativeRecords.all[from:] {
		if text, isText := record.fields["text"].(string); isText && record.fields["where"] == "activity" && strings.HasPrefix(text, prefix) {
			records = append(records, record.event)
		}
	}
	nativeRecords.Unlock()
	if fmt.Sprint(records) != "[native.record.error]" {
		t.Fatalf("records %v, want one native.record.error", records)
	}
}
