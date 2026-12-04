//go:build windows

package windows

import (
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var procShowWindow = user32.NewProc("ShowWindow")

// holdsForeground reports whether the foreground window belongs to this process. No foreground window means that it does not.
func holdsForeground() bool {
	// default: GetForegroundWindow sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	foreground, _, _ := procGetForegroundWindow.Call()
	var process uint32
	// The thread that it answers is not needed, and a window that is gone leaves process 0.
	if _, err := sys.GetWindowThreadProcessId(sys.HWND(foreground), &process); err != nil {
		return false
	}
	return process == sys.GetCurrentProcessId()
}

// showHold is the hold of the next show of a window that is not on the screen (holdNextShow): set while it waits for a show, and
// the held window once a show was held.
var showHold struct {
	sync.Mutex
	set    bool
	held   uintptr
	report func(window uintptr)
}

// holdNextShow holds the next show of a window that is not shown: ShowWindow leaves that window off the screen and calls held with
// it. It fails while a hold is set or a window is held.
func holdNextShow(held func(window uintptr)) bool {
	showHold.Lock()
	defer showHold.Unlock()
	if showHold.set || showHold.held != 0 {
		return false
	}
	showHold.set, showHold.report = true, held
	return true
}

// releaseHeldShow ends the hold and returns the held window, 0 when no show was held; the caller shows that window.
func releaseHeldShow() uintptr {
	showHold.Lock()
	defer showHold.Unlock()
	window := showHold.held
	showHold.set, showHold.held, showHold.report = false, 0, nil
	return window
}

// showNow shows window without taking the front from another application.
func showNow(window uintptr) {
	// default: ShowWindow answers whether the window was shown before, which is no failure.
	procShowWindow.Call(window, uintptr(showCommand(holdsForeground())))
}

// ShowWindow answers no failure: the system call reports only whether the window was already shown. The show of a window that is
// not shown while a hold is set is held (holdNextShow).
func (implementation) ShowWindow(window platform.Window) error {
	showHold.Lock()
	// default: IsWindowVisible sets no error that GetLastError reads, so its value is the whole answer.
	shown, _, _ := procIsWindowVisible.Call(uintptr(window))
	if showHold.set && showHold.held == 0 && shown == 0 {
		showHold.held = uintptr(window)
		report := showHold.report
		showHold.Unlock()
		report(uintptr(window))
		return nil
	}
	showHold.Unlock()
	showNow(uintptr(window))
	return nil
}
