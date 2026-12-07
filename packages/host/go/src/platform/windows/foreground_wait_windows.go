//go:build windows

package windows

import (
	"fmt"
	"os"
	"syscall"
)

var (
	procSetWinEventHook = user32.NewProc("SetWinEventHook")
	procUnhookWinEvent  = user32.NewProc("UnhookWinEvent")
)

const (
	eventSystemForeground = 0x0003 // EVENT_SYSTEM_FOREGROUND
	winEventOutOfContext  = 0x0000 // WINEVENT_OUTOFCONTEXT
)

// foregroundHooks holds the listener of each foreground hook. The hooks are out of context, so the system calls the callback in the
// message loop of the thread that set the hook, the UI thread, and only that thread reads and writes the map.
var foregroundHooks = map[uintptr]func(){}

// foregroundCallback is the one WINEVENTPROC of the foreground hooks; a callback of syscall.NewCallback is never released, so the
// hooks share it.
var foregroundCallback = syscall.NewCallback(func(hook, _, _, _, _, _, _ uintptr) uintptr {
	if changed, ok := foregroundHooks[hook]; ok {
		changed()
	}
	return 0
})

// foregroundWindow reads the foreground window.
func foregroundWindow() uintptr {
	// default: GetForegroundWindow sets no error that GetLastError reads, so its value is the whole answer and the error of Call holds nothing.
	foreground, _, _ := procGetForegroundWindow.Call()
	return foreground
}

// watchForeground calls changed at each EVENT_SYSTEM_FOREGROUND until the returned stop. Call it and the stop on the UI thread.
func watchForeground(changed func()) (func(), error) {
	hook, _, err := procSetWinEventHook.Call(eventSystemForeground, eventSystemForeground, 0, foregroundCallback, 0, 0, winEventOutOfContext)
	if hook == 0 {
		return nil, fmt.Errorf("SetWinEventHook: %w", err)
	}
	foregroundHooks[hook] = changed
	return func() {
		delete(foregroundHooks, hook)
		if unhooked, _, err := procUnhookWinEvent.Call(hook); unhooked == 0 {
			// A hook that does not end calls a callback that finds no listener, so its failure is only recorded.
			fmt.Fprintf(os.Stderr, "UnhookWinEvent: %v\n", err)
		}
	}, nil
}

// foregroundOfUIThread is the source of a wait for the foreground on the UI thread.
var foregroundOfUIThread = foregroundSource{read: foregroundWindow, watch: watchForeground, after: afterOnUIThread}
