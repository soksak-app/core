//go:build windows

package windows

import (
	"fmt"
	"sync/atomic"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

// The activity of the application and of its windows on Windows (docs/spec/logging.md#entrances). Windows has no native library,
// so the platform code records the events of the activity observers of the other systems in the host event log, with their names,
// classes and fields. The observers run on the UI thread, whose message loop delivers the events of the system to them.

var procCoCreateInstance = ole32.NewProc("CoCreateInstance")

const (
	eventSystemMinimizeStart = 0x0016
	eventSystemMinimizeEnd   = 0x0017
	objectWindow             = 0 // OBJID_WINDOW
	childSelf                = 0 // CHILDID_SELF
	wmDisplayChange          = 0x007E
	wmSettingChange          = 0x001A
	spiSetWorkArea           = 0x002F
	wsExToolWindow           = 0x00000080
	classContextInProcess    = 0x1        // CLSCTX_INPROC_SERVER
	profileSinkFlagActive    = 0x1        // TF_IPSINK_FLAG_ACTIVE
	resultNoInterface        = 0x80004002 // E_NOINTERFACE

	// The vtable slot of ITfSource that this file calls (msctf.h).
	sourceAdviseSink = 3
)

var (
	clsidThreadManager       = sys.GUID{Data1: 0x529a9e6b, Data2: 0x6587, Data3: 0x4f23, Data4: [8]byte{0xab, 0x9e, 0x9c, 0x7d, 0x68, 0x3e, 0x3c, 0x50}}
	iidThreadManager         = sys.GUID{Data1: 0xaa80e801, Data2: 0x2021, Data3: 0x11d2, Data4: [8]byte{0x93, 0xe0, 0x00, 0x60, 0xb0, 0x67, 0xb8, 0x6e}}
	iidSource                = sys.GUID{Data1: 0x4ea48a35, Data2: 0x60ae, Data3: 0x446f, Data4: [8]byte{0x8f, 0xd6, 0xe6, 0xa8, 0xd8, 0x24, 0x59, 0xf7}}
	iidProfileActivationSink = sys.GUID{Data1: 0x71c6e74e, Data2: 0x0f28, Data3: 0x11d8, Data4: [8]byte{0xa8, 0x2a, 0x00, 0x06, 0x5b, 0x84, 0x43, 0x5c}}
	iidUnknown               = sys.GUID{Data4: [8]byte{0xc0, 0, 0, 0, 0, 0, 0, 0x46}}
)

// activity is the state of the activity observers, which only the UI thread reads and changes.
var activity struct {
	installed bool
	// process is this process; active tells whether the foreground window belongs to it, and key is that window.
	process uint32
	active  bool
	key     uintptr
	// previous is the process of the foreground window before the latest change, or 0 for none.
	previous uint32
	// screenWindow receives the broadcasts of the system about the displays.
	screenWindow uintptr
	// threadManager and source are the TSF objects that hold the advised sink, kept for the life of the process.
	threadManager, source uintptr
}

// ObserveActivity installs the activity observers on the UI thread and returns after they are installed; a second call installs
// nothing more. A call on the UI thread installs them at once, and a call on another thread waits for the task of the UI thread, so
// the records of the registration follow the policy that the caller applied before it. A registration that the system refuses
// stores native.observe.failed, and the others still record their activity.
func (implementation) ObserveActivity() error {
	if onUIThread() {
		installActivityObservers()
		return nil
	}
	installed := make(chan struct{})
	if err := post(func() { defer close(installed); installActivityObservers() }); err != nil {
		return err
	}
	// The message loop of the UI thread runs the task; the host runs that loop for its whole life.
	<-installed
	return nil
}

// installActivityObservers registers the observers on the UI thread.
func installActivityObservers() {
	if activity.installed {
		return
	}
	activity.installed = true
	activity.process = sys.GetCurrentProcessId()
	foreground := uintptr(sys.GetForegroundWindow())
	activity.previous = windowProcess(foreground)
	activity.active = foreground != 0 && activity.previous == activity.process
	if activity.active {
		activity.key = foreground
	}
	// An out-of-context hook is delivered to this thread by its message loop. The foreground of every process tells the activation
	// of the application, and the minimize of the windows of this process their own state.
	winEventHook("activity.window_focus", "EVENT_SYSTEM_FOREGROUND", eventSystemForeground, eventSystemForeground, 0, foregroundHook)
	winEventHook("activity.window_state", "EVENT_SYSTEM_MINIMIZESTART..EVENT_SYSTEM_MINIMIZEEND", eventSystemMinimizeStart,
		eventSystemMinimizeEnd, activity.process, minimizeHook)
	observeScreen()
	observeInputSource()
}

// winEventHook installs an out-of-context WinEvent hook of the events first to last of process (0 for every process).
func winEventHook(source, target string, first, last, process uint32, callback uintptr) {
	hook, _, err := procSetWinEventHook.Call(uintptr(first), uintptr(last), 0, callback, uintptr(process), 0, winEventOutOfContext)
	if hook == 0 {
		recordObserveFailure(source, "win_event_hook", fmt.Errorf("SetWinEventHook: %w", err))
		return
	}
	recordRegistration(source, "win_event_hook", target, "stored")
}

// windowProcess is the process of window, or 0 for no window and for a window that is gone.
func windowProcess(window uintptr) uint32 {
	var process uint32
	// A window that is gone has no process, which leaves 0; its error names only that.
	if _, err := sys.GetWindowThreadProcessId(sys.HWND(window), &process); err != nil {
		return 0
	}
	return process
}

var foregroundHook = syscall.NewCallback(func(hook, event, window, object, child, thread, at uintptr) uintptr {
	foregroundChanged(window)
	return 0
})

// foregroundChanged records the change of the foreground window: the key window of this process resigns, the application
// activates or resigns active, and a window of this process becomes the key window, in that order. A move between two windows of
// the application changes only the key window.
func foregroundChanged(window uintptr) {
	process := windowProcess(window)
	if activity.key != 0 && activity.key != window {
		recordWindow("native.window.resign_key", activity.key)
		activity.key = 0
	}
	ours := window != 0 && process == activity.process
	if ours && !activity.active {
		activity.active = true
		// Windows has no bundle identifier, so the previous application is named by its process alone.
		platform.RecordNative("info", "native.app.activated", map[string]any{"previous_pid": uint64(activity.previous), "previous_bundle": ""})
	}
	if !ours && activity.active {
		activity.active = false
		var frontmost any
		if window != 0 {
			frontmost = uint64(process)
		}
		platform.RecordNative("info", "native.app.deactivated", map[string]any{"frontmost_pid": frontmost, "frontmost_bundle": nil})
	}
	if ours && activity.key != window {
		activity.key = window
		recordWindow("native.window.key", window)
	}
	activity.previous = process
}

var minimizeHook = syscall.NewCallback(func(hook, event, window, object, child, thread, at uintptr) uintptr {
	// The hook also reports the minimize of an object inside a window, which is no window of the application.
	if int32(object) != objectWindow || int32(child) != childSelf {
		return 0
	}
	if event == eventSystemMinimizeStart {
		recordWindow("native.window.miniaturized", window)
	} else {
		recordWindow("native.window.deminiaturized", window)
	}
	return 0
})

// recordWindow stores the event of window with its handle and the class of the focus window of its thread, the first responder of
// the other systems.
func recordWindow(event string, window uintptr) {
	// events: native.window.key, native.window.resign_key, native.window.miniaturized, native.window.deminiaturized
	platform.RecordNative("info", event, map[string]any{"window": uint64(window), "first_responder": focusClass(window)})
}

// focusClass is the class name of the focus window of the thread of window, or the empty text when the thread has no focus window
// or window is gone. A focus that cannot be read is recorded as a failure of the activity.
func focusClass(window uintptr) string {
	// silent: a window that is gone, as the key window that was closed, has no thread and no focus; the error names only that.
	thread, _ := sys.GetWindowThreadProcessId(sys.HWND(window), nil)
	if thread == 0 {
		return ""
	}
	info := sys.GUIThreadInfo{}
	info.Size = uint32(unsafe.Sizeof(info))
	if err := sys.GetGUIThreadInfo(thread, &info); err != nil {
		logError("activity", fmt.Sprintf("the focus of the window %#x cannot be read: %v", window, err))
		return ""
	}
	if info.Focus == 0 {
		return ""
	}
	return classOfFocus(uintptr(info.Focus))
}

// classOfFocus is the class name of the focus window focus, or the empty text when it cannot be read, which is recorded as a failure
// of the activity.
func classOfFocus(focus uintptr) string {
	var name [256]uint16
	copied, err := sys.GetClassName(sys.HWND(focus), &name[0], int32(len(name)))
	if copied == 0 {
		logError("activity", fmt.Sprintf("the class of the focus %#x cannot be read: %v", focus, err))
		return ""
	}
	return sys.UTF16ToString(name[:copied])
}

var screenWindowProc = syscall.NewCallback(func(window, message, wParam, lParam uintptr) uintptr {
	// A change of the displays, and a change of the work area that the taskbar makes, change the screen parameters.
	if message == wmDisplayChange || message == wmSettingChange && wParam == spiSetWorkArea {
		platform.RecordNative("info", "native.screen.changed", map[string]any{})
	}
	// default: DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
})

// observeScreen creates the window that receives the broadcasts about the displays. The system broadcasts WM_DISPLAYCHANGE and
// WM_SETTINGCHANGE to the top-level windows only, so it is a top-level window and not a message-only one; it is a tool window that is
// never shown, so it has no taskbar button, and no window list of the application holds it.
func observeScreen() {
	const source, kind = "activity.screen", "window_message"
	window, err := createWindow("soksak-activity-screen", screenWindowProc, wsExToolWindow, 0)
	if err != nil {
		recordObserveFailure(source, kind, fmt.Errorf("the window of the broadcasts: %w", err))
		return
	}
	activity.screenWindow = window
	recordRegistration(source, kind, "WM_DISPLAYCHANGE", "stored")
	recordRegistration(source, kind, "WM_SETTINGCHANGE SPI_SETWORKAREA", "stored")
}

// profileSink is the COM object ITfInputProcessorProfileActivationSink that TSF calls on the UI thread at each activation of an
// input profile, a keyboard layout or an input method. It is a variable of the package for the life of the process, because TSF
// holds its address, which the collector does not see.
var profileSink = struct{ vtable *[4]uintptr }{&profileSinkVtable}

// profileActivated receives the identifier of each input profile that TSF activates on the UI thread (input_source.go), or is nil.
var profileActivated func(identifier string)

// profileTypeKeyboardLayout is TF_PROFILETYPE_KEYBOARDLAYOUT, the profile type of a keyboard layout in TF_INPUTPROCESSORPROFILE.
const profileTypeKeyboardLayout = 2

// profileIdentifier is the platform identifier of an input profile: `layout:<language>:<keyboard layout>` for a keyboard layout and
// `tip:<language>:<class>:<profile>` for an input processor, in hexadecimal digits.
func profileIdentifier(kind uint32, language uint16, class, profile sys.GUID, layout uintptr) string {
	if kind == profileTypeKeyboardLayout {
		return fmt.Sprintf("layout:%04X:%08X", language, uint32(layout))
	}
	return fmt.Sprintf("tip:%04X:%s:%s", language, guidText(class), guidText(profile))
}

// guidText is the GUID in hexadecimal digits without braces.
func guidText(id sys.GUID) string {
	return fmt.Sprintf("%08X-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X", id.Data1, id.Data2, id.Data3, id.Data4[0], id.Data4[1],
		id.Data4[2], id.Data4[3], id.Data4[4], id.Data4[5], id.Data4[6], id.Data4[7])
}

// profileSinkRefs counts the references that TSF holds on profileSink.
var profileSinkRefs atomic.Int32

var profileSinkVtable = [4]uintptr{
	syscall.NewCallback(func(this, interfaceID, out uintptr) uintptr {
		var asked sys.GUID
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&asked)), interfaceID, unsafe.Sizeof(asked))
		if asked != iidUnknown && asked != iidProfileActivationSink {
			writeAddress(out, 0)
			return resultNoInterface
		}
		profileSinkRefs.Add(1)
		writeAddress(out, this)
		return 0
	}),
	syscall.NewCallback(func(this uintptr) uintptr { return uintptr(profileSinkRefs.Add(1)) }),
	// The object is a variable of the package, so the last release frees nothing.
	syscall.NewCallback(func(this uintptr) uintptr { return uintptr(profileSinkRefs.Add(-1)) }),
	syscall.NewCallback(func(this, profileType, language, class, category, profile, layout, flags uintptr) uintptr {
		// TSF reports the profile that was deactivated and the one that was activated; the activation is the change.
		if flags&profileSinkFlagActive != 0 {
			platform.RecordNative("info", "native.input.source_changed", map[string]any{})
			if profileActivated != nil {
				// TSF passes no class and no profile for some profiles, which read as the null GUID.
				var classID, profileID sys.GUID
				if class != 0 {
					// default: RtlMoveMemory returns nothing and sets no error.
					procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&classID)), class, unsafe.Sizeof(classID))
				}
				if profile != 0 {
					// default: RtlMoveMemory returns nothing and sets no error.
					procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&profileID)), profile, unsafe.Sizeof(profileID))
				}
				profileActivated(profileIdentifier(uint32(profileType), uint16(language), classID, profileID, layout))
			}
		}
		return 0
	}),
}

// observeInputSource advises the profile activation sink on the source of the TSF thread manager of the UI thread, which reports
// each change of the keyboard layout or of the input method of the thread.
func observeInputSource() {
	const source, kind = "activity.input_source", "tsf_sink"
	// The thread manager is an object of the single-threaded apartment of the UI thread, which the start can reach before the
	// framework entered it; a thread in that apartment answers S_FALSE, which CoInitializeEx of x/sys returns as the error 1. The UI
	// thread stays in the apartment for the life of the process, so no CoUninitialize follows (docs/spec/logging.md#entrances).
	if err := sys.CoInitializeEx(0, sys.COINIT_APARTMENTTHREADED); err != nil && err != syscall.Errno(sys.S_FALSE) {
		recordObserveFailure(source, kind, fmt.Errorf("the COM apartment of the UI thread: %w", err))
		return
	}
	var manager uintptr
	// silent: CoCreateInstance reports its failure in the HRESULT that it returns, which is checked, and not through GetLastError.
	result, _, _ := procCoCreateInstance.Call(uintptr(unsafe.Pointer(&clsidThreadManager)), 0, classContextInProcess,
		uintptr(unsafe.Pointer(&iidThreadManager)), uintptr(unsafe.Pointer(&manager)))
	if failedResult(result) {
		recordObserveFailure(source, kind, resultError("CoCreateInstance of the TSF thread manager", result))
		return
	}
	var tsfSource uintptr
	if result := comCall(manager, slotQueryInterface, uintptr(unsafe.Pointer(&iidSource)), uintptr(unsafe.Pointer(&tsfSource))); failedResult(result) {
		comCall(manager, slotRelease)
		recordObserveFailure(source, kind, resultError("ITfSource of the TSF thread manager", result))
		return
	}
	var cookie uint32
	if result := comCall(tsfSource, sourceAdviseSink, uintptr(unsafe.Pointer(&iidProfileActivationSink)),
		uintptr(unsafe.Pointer(&profileSink)), uintptr(unsafe.Pointer(&cookie))); failedResult(result) {
		comCall(tsfSource, slotRelease)
		comCall(manager, slotRelease)
		recordObserveFailure(source, kind, resultError("AdviseSink of ITfInputProcessorProfileActivationSink", result))
		return
	}
	activity.threadManager, activity.source = manager, tsfSource
	recordRegistration(source, kind, "ITfInputProcessorProfileActivationSink", "stored")
}
