//go:build darwin

package darwin

import (
	"errors"
	"fmt"
	"github.com/soksak-app/core/packages/host/go/src/platform/darwin/abi"

	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// watchers are the input receiver handles of each monitor number. They are read and changed only in main-thread steps.
var watchers = map[uintptr]handles.Handle{}

// goHost_surface_pressed receives the surface host that a press passed through; a key input is no press. The library already decided that
// the view is a surface host, so the answer of Press is not returned.
func goHost_surface_pressed(owner uintptr, view unsafe.Pointer) {
	handles.Handle(owner).Value().(platform.Input).Press(uintptr(view))
}

func goHost_surface_point(owner uintptr, phase int32, x float64, y float64) {
	handles.Handle(owner).Value().(platform.Input).Point(int(phase), float64(x), float64(y))
}

func (implementation) WatchInput(window platform.Window, input platform.Input) (uintptr, error) {
	handle := handles.NewHandle(input)
	monitor := uintptr(native.SurfaceWatchMouse(uintptr(window), uintptr(handle)))
	watchers[monitor] = handle
	return monitor, nil
}

// InjectPointer delivers input with sp_input_pointer_then of packages/native. It does not activate the application. The library
// starts each request after the answer of the request before it, so this step returns without waiting for an earlier delivery.
func (implementation) InjectPointer(window platform.Window, pointer string, x, y float64, phase, button int, deltaX, deltaY float64, clicks int, done func(platform.PointerResult, platform.ButtonHeld, uintptr)) error {
	native.InjectPointer(uintptr(window), native.CString(pointer), float64(x), float64(y), int32(phase), int32(button), float64(deltaX), float64(deltaY), int32(clicks),
		uintptr(handles.NewHandle(done)))
	return nil
}

// goHost_input_delivered announces the result of sp_input_pointer_then. The library passes held only when the result is SP_INPUT_REJECTED,
// SP_INPUT_BUTTON_HELD, SP_INPUT_POINTER_HELD, SP_INPUT_RESIZE_EDGE or SP_INPUT_INTERRUPTED and keeps it valid until done returns, and view is the web view that
// a delivered press or release reached.
func goHost_input_delivered(context uintptr, result int32, held *abi.SpInputHeld, view uintptr) {
	handle := handles.Handle(uintptr(context))
	done := handle.Value().(func(platform.PointerResult, platform.ButtonHeld, uintptr))
	handle.Delete()
	switch int32(result) {
	case abi.SP_INPUT_DELIVERED:
		done(platform.PointerDelivered, platform.ButtonHeld{}, view)
	case abi.SP_INPUT_INACTIVE:
		done(platform.PointerInactive, platform.ButtonHeld{}, 0)
	case abi.SP_INPUT_UNRECEIVED:
		done(platform.PointerUnreceived, platform.ButtonHeld{}, 0)
	case abi.SP_INPUT_BUTTON_HELD:
		done(platform.PointerButtonHeld, buttonHeld(held), 0)
	case abi.SP_INPUT_PRESS_OPEN:
		done(platform.PointerPressOpen, platform.ButtonHeld{}, 0)
	case abi.SP_INPUT_POINTER_HELD:
		done(platform.PointerHeld, pointerHeld(held), 0)
	case abi.SP_INPUT_RESIZE_EDGE:
		done(platform.PointerResizeEdge, resizeEdge(held), 0)
	case abi.SP_INPUT_INTERRUPTED:
		done(platform.PointerInterrupted, interruption(held), 0)
	case abi.SP_INPUT_REJECTED:
		done(platform.PointerRejected, rejection(held), 0)
	default:
		panic(fmt.Sprintf("sp_input_pointer_then reported the unknown result %d", result))
	}
}

// buttonHeld reads sp_input_held. When pid is -1, there is no frontmost application. A notification of this result without a state is
// a contract violation of the library, so it stops and names the violation.
func buttonHeld(held *abi.SpInputHeld) platform.ButtonHeld {
	if held == nil {
		panic("sp_input_pointer_then reported SP_INPUT_BUTTON_HELD without its state")
	}
	result := platform.ButtonHeld{Mask: uint64(held.Mask)}
	if held.Pid >= 0 {
		result.Frontmost = &platform.FrontmostApplication{PID: int(held.Pid)}
		if held.BundleIdentifier != nil {
			result.Frontmost.BundleIdentifier = native.GoString(held.BundleIdentifier)
		}
	}
	return result
}

// pointerHeld reads the pointer and the reason of sp_input_held. A notification of this result without them is a contract violation
// of the library, so it stops and names the violation.
func pointerHeld(held *abi.SpInputHeld) platform.ButtonHeld {
	if held == nil || held.Pointer == nil || held.Reason == nil {
		panic("sp_input_pointer_then reported SP_INPUT_POINTER_HELD without its pointer and reason")
	}
	return platform.ButtonHeld{Pointer: native.GoString(held.Pointer), Reason: native.GoString(held.Reason)}
}

// resizeEdge reads the message of an SP_INPUT_RESIZE_EDGE refusal from sp_input_held. A notification of this result without it is
// a contract violation of the library, so it stops and names the violation.
func resizeEdge(held *abi.SpInputHeld) platform.ButtonHeld {
	if held == nil || held.Reason == nil {
		panic("sp_input_pointer_then reported SP_INPUT_RESIZE_EDGE without its message")
	}
	return platform.ButtonHeld{Reason: native.GoString(held.Reason)}
}

// rejection reads the reason of an SP_INPUT_REJECTED refusal from sp_input_held. A notification of this result without it is a
// contract violation of the library, so it stops and names the violation.
func rejection(held *abi.SpInputHeld) platform.ButtonHeld {
	if held == nil || held.Reason == nil {
		panic("sp_input_pointer_then reported SP_INPUT_REJECTED without its reason")
	}
	return platform.ButtonHeld{Reason: native.GoString(held.Reason)}
}

// interruption reads the message of an SP_INPUT_INTERRUPTED refusal from sp_input_held. A notification of this result without it is
// a contract violation of the library, so it stops and names the violation.
func interruption(held *abi.SpInputHeld) platform.ButtonHeld {
	if held == nil || held.Reason == nil {
		panic("sp_input_pointer_then reported SP_INPUT_INTERRUPTED without its message")
	}
	return platform.ButtonHeld{Reason: native.GoString(held.Reason)}
}

func goHost_input_activated(context uintptr, result int32, frontmost *byte) {
	handle := handles.Handle(uintptr(context))
	done := handle.Value().(func(error))
	handle.Delete()
	name := "unknown"
	if frontmost != nil {
		name = native.GoString(frontmost)
	}
	done(activationResult(int32(result), name))
}

// activationResult converts the result of sp_input_activate to an error that names the stage where it stopped and the frontmost application
// (docs/spec/exposure.md#methods).
func activationResult(result int32, frontmost string) error {
	switch result {
	case abi.SP_ACTIVATE_DONE:
		return nil
	case abi.SP_ACTIVATE_NOT_KEY:
		return fmt.Errorf("the window did not become key; the frontmost application is %s", frontmost)
	case abi.SP_ACTIVATE_PENDING:
		return fmt.Errorf("the webviews did not apply the active state; the frontmost application is %s", frontmost)
	case abi.SP_ACTIVATE_LOST:
		return fmt.Errorf("the window lost activation before the webviews applied the active state; the frontmost application is %s", frontmost)
	default:
		return errors.New("the window cannot be activated")
	}
}

// ActivateWindow makes the window the key window with sp_input_activate of packages/native.
func (implementation) ActivateWindow(window platform.Window, x, y float64, done func(error)) error {
	native.ActivateWindowAt(uintptr(window), float64(x), float64(y), uintptr(handles.NewHandle(done)))
	return nil
}

// InjectKey delivers input with sp_input_key of packages/native and returns the reason that the library judged for a refusal. When
// text is empty, it types key.
func (implementation) InjectKey(window platform.Window, key, text string, modifiers uint, down bool) (platform.PointerResult, string, error) {
	name := native.CString(key)
	defer native.Free(unsafe.Pointer(name))
	var typed *byte
	if text != "" {
		typed = native.CString(text)
		defer native.Free(unsafe.Pointer(typed))
	}
	// The library sets the reason to a static text that stays valid, an empty text for a delivered key.
	var reason *byte
	result := native.MainSpInputKey(uintptr(window), name, typed, uint32(modifiers), bool(down), &reason)
	if reason == nil {
		panic("main_sp_input_key answered without its reason")
	}
	switch result {
	case abi.SP_INPUT_DELIVERED:
		return platform.PointerDelivered, "", nil
	case abi.SP_INPUT_INACTIVE:
		return platform.PointerInactive, native.GoString(reason), nil
	default:
		return platform.PointerRejected, native.GoString(reason), nil
	}
}

// VirtualKeyEnd ends the virtual key window with the reason through the main-thread entry of packages/native; the native
// side is idempotent and writes one native.input.virtual record of the reason.
func (implementation) VirtualKeyEnd(reason string) error {
	held := native.CString(reason)
	defer native.Free(unsafe.Pointer(held))
	native.MainSpInputVirtualEnd(held)
	return nil
}

// InjectText gives a step of a composition with sp_input_text of packages/native.
func (implementation) InjectText(window platform.Window, phase int, text string, selectionStart, selectionLength, replacementStart,
	replacementLength int) (platform.PointerResult, error) {
	var typed *byte
	if phase != abi.SP_INPUT_TEXT_UNMARK {
		typed = native.CString(text)
		defer native.Free(unsafe.Pointer(typed))
	}
	switch native.MainSpInputText(uintptr(window), int32(phase), typed, int64(selectionStart), int64(selectionLength),
		int64(replacementStart), int64(replacementLength)) {
	case abi.SP_INPUT_DELIVERED:
		return platform.PointerDelivered, nil
	default:
		return platform.PointerRejected, nil
	}
}

func (implementation) UnwatchInput(monitor uintptr) {
	if handle, ok := watchers[monitor]; ok {
		native.SurfaceUnwatchMouse(uintptr(monitor))
		handle.Delete()
		delete(watchers, monitor)
	}
}
