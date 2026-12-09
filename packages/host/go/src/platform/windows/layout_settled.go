//go:build windows

package windows

// The settled and the refresh waits of a window on Windows (docs/spec/native-surfaces.md#displays-and-presentation-on-windows), the
// twin of layout.rs of the Rust host. A settled wait runs its presentation, the presentation wait of the main web view or the function
// of a window without one, waits after its answer for the end of the open transaction of its window, and ends after the next
// composition of the desktop window manager with the time after it. A refresh wait ends after the next composition. DwmFlush blocks
// its thread until that composition, so it runs on a goroutine, which posts the registered message soksak-layout-composed (WPARAM the
// number of the wait, LPARAM the HRESULT of DwmFlush) to the window; the layout subclass ends the wait there on the thread of the
// window, and ends every wait of the window at its destruction. Call every function on the UI thread.

import (
	"encoding/json"
	"errors"
	"fmt"
	"sync"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var procDwmFlush = dwmapi.NewProc("DwmFlush")

// The stages of a wait in the settle state: its presentation runs, it waits for the end of the open transaction of its window, or it
// waits for the next composition.
const (
	stagePresentation = "presentation"
	stageTransaction  = "transaction"
	stageFrame        = "frame"
)

// settledWait is a settled or a refresh wait of a window that has not ended: its window, its stage, its start (ms, clock of the
// capture), whether it is a settled wait, whether an injected failure ends it, and its function.
type settledWait struct {
	window   uintptr
	stage    string
	started  float64
	settled  bool
	injected bool
	done     func(float64, error)
}

// settledWaits holds each wait that has not ended by its number, the number of the last wait, and whether the next settled wait
// fails, for the checks.
var settledWaits = struct {
	sync.Mutex
	of       map[uint64]*settledWait
	last     uint64
	injected bool
}{of: map[uint64]*settledWait{}}

// layoutComposedMessage is the message that the goroutine of a composition wait posts to the window of the wait after the next
// composition. The message is registered, as the start message is.
var layoutComposedMessage = sync.OnceValues(func() (uintptr, error) {
	name, err := sys.UTF16PtrFromString("soksak-layout-composed")
	if err != nil {
		return 0, err
	}
	message, _, err := procRegisterWindowMessageW.Call(uintptr(unsafe.Pointer(name)))
	if message == 0 {
		return 0, fmt.Errorf("layout composed message: %w", err)
	}
	return message, nil
})

// subclassForWaits subclasses window for its layout state, which keeps the one subclass of layoutSubclass, so its subclass ends its
// waits. A window that is no window is refused with an error.
func subclassForWaits(window uintptr) error {
	if _, err := layoutStartMessage(); err != nil {
		return err
	}
	if _, err := layoutComposedMessage(); err != nil {
		return err
	}
	// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
	if done, _, _ := procSetWindowSubclass.Call(window, layoutProcedure(), layoutSubclass, 0); done == 0 {
		return fmt.Errorf("the window %#x was not subclassed for its layout transactions", window)
	}
	return nil
}

// waitClock is the time of the clock of the capture in ms.
func waitClock() (float64, error) {
	now, err := (implementation{}).MonotonicNanos()
	if err != nil {
		return 0, err
	}
	return float64(now) / 1e6, nil
}

// holdPresentation keeps made until the settled wait that takes it releases it, and returns its address.
func holdPresentation(made *presentation) unsafe.Pointer {
	address := unsafe.Pointer(made)
	presentations.Lock()
	presentations.of[address] = made
	presentations.Unlock()
	return address
}

// FunctionPresentation makes the presentation of a window without a main web view, whose settled wait calls present to bring the next
// frame of the framework to the screen. The caller owns it until it passes it to AfterSettled.
func (implementation) FunctionPresentation(present func(presented func(err error)) error) (unsafe.Pointer, error) {
	if present == nil {
		return nil, errors.New("native presentation: the presentation has no function")
	}
	return holdPresentation(&presentation{present: present}), nil
}

// AfterSettled takes the presentation present and releases it at the end of the wait: runs it, and after its answer and the end of
// the open transaction of window, calls done after the next composition of the desktop window manager with the time after it. A failed
// presentation, the destruction of window and an injected failure end the wait with an error.
func (implementation) AfterSettled(window platform.Window, present unsafe.Pointer, done func(displayed float64, err error)) error {
	presentations.Lock()
	made := presentations.of[present]
	delete(presentations.of, present)
	presentations.Unlock()
	if made == nil {
		return fmt.Errorf("the presentation %p is not held", present)
	}
	if err := subclassForWaits(uintptr(window)); err != nil {
		return err
	}
	started, err := waitClock()
	if err != nil {
		return err
	}
	settledWaits.Lock()
	injected := settledWaits.injected
	settledWaits.injected = false
	settledWaits.Unlock()
	number := addWait(&settledWait{window: uintptr(window), stage: stagePresentation, started: started, settled: true, injected: injected,
		done: done})
	answer := func(err error) { presentedWait(number, err) }
	if made.present != nil {
		err = made.present(answer)
	} else if view, viewErr := mainWebviewOf(made.window); viewErr != nil {
		err = fmt.Errorf("native presentation: %w", viewErr)
	} else if view.present == nil {
		err = errors.New("native presentation: the main web view has no presentation wait")
	} else {
		err = view.present(answer)
	}
	if err != nil {
		endWait(number, 0, err)
	}
	return nil
}

// AfterRefresh calls done on the UI thread after the next composition of the desktop window manager with the time after it. A handle
// that names no window and a minimized window, which the desktop window manager does not compose, are refused with an error.
func (implementation) AfterRefresh(window platform.Window, done func(refreshed float64, err error)) error {
	// default: IsWindow answers only the flag, refused below when false.
	if valid, _, _ := procIsWindow.Call(uintptr(window)); valid == 0 {
		return fmt.Errorf("the window %#x is no window", uintptr(window))
	}
	// default: IsIconic answers only the flag.
	if iconic, _, _ := procIsIconic.Call(uintptr(window)); iconic != 0 {
		return fmt.Errorf("the window %#x is minimized, so no composition shows it", uintptr(window))
	}
	if err := subclassForWaits(uintptr(window)); err != nil {
		return err
	}
	started, err := waitClock()
	if err != nil {
		return err
	}
	compose(addWait(&settledWait{window: uintptr(window), stage: stageFrame, started: started, done: done}))
	return nil
}

// InjectSettledFailure makes the next settled wait fail once.
func (implementation) InjectSettledFailure(platform.Window) error {
	settledWaits.Lock()
	settledWaits.injected = true
	settledWaits.Unlock()
	return nil
}

func addWait(wait *settledWait) uint64 {
	settledWaits.Lock()
	defer settledWaits.Unlock()
	settledWaits.last++
	settledWaits.of[settledWaits.last] = wait
	return settledWaits.last
}

// endWait ends the wait number with time or err, or with the injected failure when the wait took one. A wait that ended already ends
// nothing.
func endWait(number uint64, time float64, err error) {
	settledWaits.Lock()
	wait := settledWaits.of[number]
	delete(settledWaits.of, number)
	settledWaits.Unlock()
	if wait == nil {
		return
	}
	if err == nil && wait.injected {
		err = errors.New("the settled wait failed by an injected failure")
	}
	wait.done(time, err)
}

// presentedWait is the answer of the presentation of the settled wait number: a failure ends the wait, and a presentation waits for
// the end of the open transaction of its window and then for the next composition.
func presentedWait(number uint64, err error) {
	if err != nil {
		endWait(number, 0, err)
		return
	}
	settledWaits.Lock()
	wait := settledWaits.of[number]
	if wait != nil {
		wait.stage = stageTransaction
	}
	settledWaits.Unlock()
	if wait == nil {
		return
	}
	layouts.Lock()
	_, open := layouts.open[wait.window]
	layouts.Unlock()
	if !open {
		compose(number)
	}
}

// composeHeld moves the settled waits of window that waited for the end of its transaction on to the next composition.
func composeHeld(window uintptr) {
	var held []uint64
	settledWaits.Lock()
	for number, wait := range settledWaits.of {
		if wait.window == window && wait.stage == stageTransaction {
			held = append(held, number)
		}
	}
	settledWaits.Unlock()
	for _, number := range held {
		compose(number)
	}
}

// compose waits for the next composition of the desktop window manager for the wait number on a goroutine, which posts the composed
// message to the window of the wait.
func compose(number uint64) {
	settledWaits.Lock()
	wait := settledWaits.of[number]
	if wait != nil {
		wait.stage = stageFrame
	}
	settledWaits.Unlock()
	if wait == nil {
		return
	}
	message, err := layoutComposedMessage()
	if err != nil {
		endWait(number, 0, err)
		return
	}
	window := wait.window
	go func() {
		// default: DwmFlush reports its failure in the HRESULT that it returns, which the message carries.
		flushed, _, _ := procDwmFlush.Call()
		// silent: a window destroyed before the post ended the wait at its WM_DESTROY.
		procPostMessageW.Call(window, message, uintptr(number), uintptr(uint32(flushed)))
	}()
}

// composedWait is the composed message of the wait number with the HRESULT of DwmFlush.
func composedWait(number uint64, flushed int32) {
	if flushed != 0 {
		endWait(number, 0, fmt.Errorf("the desktop window manager did not compose: %#x", uint32(flushed)))
		return
	}
	now, err := waitClock()
	endWait(number, now, err)
}

// endWindowWaits ends the waits of a destroyed window with its failure.
func endWindowWaits(window uintptr) {
	var ended []uint64
	settledWaits.Lock()
	for number, wait := range settledWaits.of {
		if wait.window == window {
			ended = append(ended, number)
		}
	}
	settledWaits.Unlock()
	for _, number := range ended {
		endWait(number, 0, fmt.Errorf("the window %#x closed before its wait ended", window))
	}
}

// settledWaitStates returns each settled wait that has not ended with its window, its stage and its age in ms at now.
func settledWaitStates(now float64) []map[string]any {
	states := []map[string]any{}
	settledWaits.Lock()
	defer settledWaits.Unlock()
	for _, wait := range settledWaits.of {
		if wait.settled {
			states = append(states, map[string]any{"window": wait.window, "stage": wait.stage, "ms": now - wait.started})
		}
	}
	return states
}

// Screens returns the displays [{x, y, width, height, scale}] as JSON: the frame of each monitor in the order of EnumDisplayMonitors,
// in points of its effective DPI, with that scale.
func (implementation) Screens() (string, error) {
	displayMonitors.Lock()
	displayMonitors.found = nil
	listed, _, err := procEnumDisplayMonitors.Call(0, 0, addDisplayMonitor, 0)
	monitors := displayMonitors.found
	displayMonitors.Unlock()
	if listed == 0 {
		return "", fmt.Errorf("monitor enumeration: %w", err)
	}
	screens := make([]map[string]float64, 0, len(monitors))
	for _, monitor := range monitors {
		info := monitorInfo{size: uint32(unsafe.Sizeof(monitorInfo{}))}
		if read, _, err := procGetMonitorInfoW.Call(monitor, uintptr(unsafe.Pointer(&info))); read == 0 {
			return "", fmt.Errorf("monitor %#x: %w", monitor, err)
		}
		var dpiX, dpiY uint32
		// default: GetDpiForMonitor reports its failure in the HRESULT that it returns.
		if result, _, _ := procGetDpiForMonitor.Call(monitor, mdtEffectiveDpi, uintptr(unsafe.Pointer(&dpiX)),
			uintptr(unsafe.Pointer(&dpiY))); failedResult(result) {
			return "", resultError(fmt.Sprintf("DPI of monitor %#x", monitor), result)
		}
		if dpiX == 0 {
			return "", fmt.Errorf("monitor %#x has no DPI", monitor)
		}
		scale := float64(dpiX) / 96
		frame := info.monitor
		screens = append(screens, map[string]float64{
			"x": float64(frame.left) / scale, "y": float64(frame.top) / scale,
			"width": float64(frame.right-frame.left) / scale, "height": float64(frame.bottom-frame.top) / scale,
			"scale": scale,
		})
	}
	text, err := json.Marshal(screens)
	if err != nil {
		return "", err
	}
	return string(text), nil
}

// The DPI of a monitor (shellscalingapi.h): GetDpiForMonitor of shcore with MDT_EFFECTIVE_DPI.
var procGetDpiForMonitor = sys.NewLazySystemDLL("shcore.dll").NewProc("GetDpiForMonitor")

const mdtEffectiveDpi = 0

// WindowRefreshRate returns the refresh rate (Hz) of the monitor that holds the most of window, or nil when the window is on no monitor
// or the mode names the default rate of the hardware. A handle that names no window is refused with an error.
func (implementation) WindowRefreshRate(window platform.Window) (*int, error) {
	// default: IsWindow answers only the flag, refused below when false.
	if valid, _, _ := procIsWindow.Call(uintptr(window)); valid == 0 {
		return nil, fmt.Errorf("the window %#x is no window", uintptr(window))
	}
	return refreshRate(uintptr(window))
}
