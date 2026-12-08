//go:build windows

package platform

import (
	"fmt"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

var (
	user32   = sys.NewLazySystemDLL("user32.dll")
	kernel32 = sys.NewLazySystemDLL("kernel32.dll")

	procRegisterClassExW = user32.NewProc("RegisterClassExW")
	procCreateWindowExW  = user32.NewProc("CreateWindowExW")
	procDefWindowProcW   = user32.NewProc("DefWindowProcW")
	procPostMessageW     = user32.NewProc("PostMessageW")
	procPostQuitMessage  = user32.NewProc("PostQuitMessage")
	procGetMessageW      = user32.NewProc("GetMessageW")
	procTranslateMessage = user32.NewProc("TranslateMessage")
	procDispatchMessageW = user32.NewProc("DispatchMessageW")
	procGetModuleHandleW = kernel32.NewProc("GetModuleHandleW")
)

const (
	// hwndMessage is HWND_MESSAGE, (HWND)-3, the parent of a message-only window.
	hwndMessage = ^uintptr(2)
	// mainLoopPerform makes the window of the main loop call perform, and mainLoopStop makes it end the loop (WM_APP + 1, WM_APP + 2).
	mainLoopPerform = 0x8000 + 1
	mainLoopStop    = 0x8000 + 2
)

// mainLoopClass is WNDCLASSEXW.
type mainLoopClass struct {
	size, style                        uint32
	proc                               uintptr
	classExtra, windowExtra            int32
	instance, icon, cursor, background uintptr
	menuName, className                *uint16
	iconSmall                          uintptr
}

// mainLoopMessage is MSG.
type mainLoopMessage struct {
	window         uintptr
	message        uint32
	wParam, lParam uintptr
	time           uint32
	x, y           int32
	private        uint32
}

// mainThread is the thread that started the process: the Go runtime runs the package initialization on the main goroutine locked to
// that thread.
var mainThread = sys.GetCurrentThreadId()

// MainLoop is the run loop of the main thread of a test process. Run runs it on the main thread until Stop, and each Signal makes it call
// the perform function of StartMainLoop on the main thread. On Windows it is the message loop of the main thread, as the Windows host
// runs its UI thread: it dispatches the messages of every window of the thread, so the tasks that the Windows platform queues for its
// UI thread, whose message window InstallMainThread creates on the main thread, run in the same loop.
type MainLoop struct{ window uintptr }

// StartMainLoop creates on the main thread the message-only window whose messages call perform and end the loop. The caller runs on the
// main thread, which TestMain keeps by the lock of its init function.
func StartMainLoop(perform func()) (*MainLoop, error) {
	if current := sys.GetCurrentThreadId(); current != mainThread {
		return nil, fmt.Errorf("the main loop of the tests starts on thread %d, not on the main thread %d of the process", current, mainThread)
	}
	name, err := sys.UTF16PtrFromString("soksak-test-main-loop")
	if err != nil {
		return nil, err
	}
	instance, _, err := procGetModuleHandleW.Call(0)
	if instance == 0 {
		return nil, fmt.Errorf("the module of the main loop of the tests: %w", err)
	}
	class := mainLoopClass{instance: instance, className: name, proc: syscall.NewCallback(func(window, message, wParam, lParam uintptr) uintptr {
		switch message {
		case mainLoopPerform:
			perform()
			return 0
		case mainLoopStop:
			procPostQuitMessage.Call(0)
			return 0
		}
		// DefWindowProcW sets no error that GetLastError reads, so its value is the whole answer.
		result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
		return result
	})}
	class.size = uint32(unsafe.Sizeof(class))
	if atom, _, err := procRegisterClassExW.Call(uintptr(unsafe.Pointer(&class))); atom == 0 {
		return nil, fmt.Errorf("the window class of the main loop of the tests: %w", err)
	}
	window, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(name)), 0, 0, 0, 0, 0, 0, hwndMessage, 0, instance, 0)
	if window == 0 {
		return nil, fmt.Errorf("the window of the main loop of the tests: %w", err)
	}
	return &MainLoop{window: window}, nil
}

// Run runs the message loop of the calling thread, which is the main thread, until Stop.
func (l *MainLoop) Run() {
	for {
		var message mainLoopMessage
		got, _, err := procGetMessageW.Call(uintptr(unsafe.Pointer(&message)), 0, 0, 0)
		if int32(got) == 0 {
			return
		}
		if int32(got) < 0 {
			panic(fmt.Sprintf("the message loop of the tests: GetMessageW: %v", err))
		}
		// TranslateMessage answers only whether it posted a character message, and the result of a dispatch is the result of the
		// window procedure, which reports its own failures.
		procTranslateMessage.Call(uintptr(unsafe.Pointer(&message)))
		procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message)))
	}
}

// Signal makes the main loop call perform on the main thread. Any goroutine calls it.
func (l *MainLoop) Signal() { l.post(mainLoopPerform) }

// Stop ends Run. Any goroutine calls it: the window procedure posts WM_QUIT to the main thread.
func (l *MainLoop) Stop() { l.post(mainLoopStop) }

// post posts message to the window of the main loop. A full message queue refuses it, which leaves the loop without the step, so the
// refusal ends the test process with its cause.
func (l *MainLoop) post(message uintptr) {
	if posted, _, err := procPostMessageW.Call(l.window, message, 0, 0); posted == 0 {
		panic(fmt.Sprintf("PostMessageW to the main loop of the tests: %v", err))
	}
}

// IsMainThread tells whether the calling thread is the main thread of the process.
func IsMainThread() bool { return sys.GetCurrentThreadId() == mainThread }
