//go:build linux

package linux

// Native input delivery and window activation through the input functions of the native library (host_api_input.h). Each
// function runs its native call on the main thread through hostRunOnMain, and the library answers a delivery and an activation
// through the callbacks input_delivered and input_activated with the handle that the call took (callback_handlers.go).

import (
	"errors"
	"fmt"
	"strings"
	"structs"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The result values of sp_input_pointer and sp_input_activate (input_inject.h).
const (
	spInputDelivered   = 0
	spInputRejected    = 1
	spInputInactive    = 2
	spInputUnreceived  = 3
	spInputButtonHeld  = 4
	spInputPressOpen   = 5
	spInputPointerHeld = 6
	spInputResizeEdge  = 7
	spInputInterrupted = 8
	spActivateDone     = 0
	spActivateNotKey   = 3
	spActivatePending  = 4
	spActivateLost     = 5
)

// spInputHeld is sp_input_held of packages/native: the state of the attempt that was rejected with SP_INPUT_REJECTED,
// SP_INPUT_BUTTON_HELD, SP_INPUT_POINTER_HELD, SP_INPUT_RESIZE_EDGE or SP_INPUT_INTERRUPTED.
type spInputHeld struct {
	_    structs.HostLayout
	mask uint64
	// pid is the pid of the frontmost application, -1 when there is none.
	pid int32
	// bundleIdentifier is nil when there is none.
	bundleIdentifier *byte
	// pointer is the pointer that holds the press of an SP_INPUT_POINTER_HELD rejection.
	pointer *byte
	// reason is the state that the press of that pointer holds, the message of an SP_INPUT_RESIZE_EDGE or SP_INPUT_INTERRUPTED
	// refusal, or the reason of an SP_INPUT_REJECTED refusal.
	reason *byte
}

var (
	activateWindowAt      func(window uintptr, x, y float64, handle uintptr)
	injectPointer         func(window uintptr, pointer *byte, x, y float64, phase, button int32, deltaX, deltaY float64, clicks int32, handle uintptr)
	mainSpInputKey        func(window uintptr, key string, text *byte, modifiers uint32, down bool, reason **byte) int32
	mainSpInputVirtualEnd func(reason string)
	surfaceWatchMouse     func(window, owner uintptr) uintptr
	surfaceUnwatchMouse   func(monitor uintptr)
	mainSpInputText       func(window uintptr, phase int32, text *byte, selectionStart, selectionLength, replacementStart, replacementLength int64) int32
)

// watchers are the input handles of each monitor. They are read and changed only in main-thread steps, which also run the
// callbacks of the watches.
var watchers = map[uintptr]handles.Handle{}

// surfacePressed is the callback surface_pressed: it gives the surface host of a press to the input of owner. The library already
// decided that the view is a surface host, so the answer of Press is not used.
func surfacePressed(owner uintptr, view unsafe.Pointer) {
	handles.Handle(owner).Value().(platform.Input).Press(uintptr(view))
}

// surfacePoint is the callback surface_point: it gives a step of the drag of a press over a surface host to the input of owner.
func surfacePoint(owner uintptr, phase int32, x, y float64) {
	handles.Handle(owner).Value().(platform.Input).Point(int(phase), x, y)
}

// WatchInput watches the presses of the left button over the surface hosts of window and their drags with surfaceWatchMouse.
// Call it in a main-thread step.
func (implementation) WatchInput(window platform.Window, input platform.Input) (uintptr, error) {
	handle := handles.NewHandle(input)
	monitor := surfaceWatchMouse(uintptr(window), uintptr(handle))
	if monitor == 0 {
		handle.Delete()
		return 0, fmt.Errorf("surfaceWatchMouse refused the window %#x, which is no GTK window", uintptr(window))
	}
	watchers[monitor] = handle
	return monitor, nil
}

// UnwatchInput ends the watch of monitor and releases its input. A monitor that no watch holds is left alone, as on macOS. Call it
// in a main-thread step.
func (implementation) UnwatchInput(monitor uintptr) {
	if handle, ok := watchers[monitor]; ok {
		surfaceUnwatchMouse(monitor)
		handle.Delete()
		delete(watchers, monitor)
	}
}

func init() {
	bind("activateWindowAt", &activateWindowAt)
	bind("injectPointer", &injectPointer)
	bind("main_sp_input_key", &mainSpInputKey)
	bind("main_sp_input_virtual_end", &mainSpInputVirtualEnd)
	bind("surfaceWatchMouse", &surfaceWatchMouse)
	bind("surfaceUnwatchMouse", &surfaceUnwatchMouse)
	bind("main_sp_input_text", &mainSpInputText)
}

// withoutNul returns the error of a text that holds a NUL character, which a C text cannot carry.
func withoutNul(what, text string) error {
	if strings.IndexByte(text, 0) >= 0 {
		return fmt.Errorf("%s holds a NUL character", what)
	}
	return nil
}

// InjectPointer delivers pointer input to the window and reports the result with done. A press and a release are reported after
// the document received them, or as unreceived at the event that ended the wait without the receipt. The library starts each
// request after the answer of the request before it, so this step returns without waiting for an earlier delivery.
func (implementation) InjectPointer(window platform.Window, pointer string, x, y float64, phase, button int, deltaX, deltaY float64, clicks int, done func(platform.PointerResult, platform.ButtonHeld, uintptr)) error {
	if err := withoutNul("pointer input: the pointer name", pointer); err != nil {
		return err
	}
	// injectPointer frees the name with free after the delivery took it, so the name is a copy that malloc allocated.
	owned := strdup(pointer)
	if owned == nil {
		return errors.New("pointer input: no memory for the copy of the pointer name")
	}
	injectPointer(uintptr(window), owned, x, y, int32(phase), int32(button), deltaX, deltaY, int32(clicks), uintptr(handles.NewHandle(done)))
	return nil
}

// inputDelivered is the callback input_delivered. The library passes held only for SP_INPUT_REJECTED, SP_INPUT_BUTTON_HELD,
// SP_INPUT_POINTER_HELD, SP_INPUT_RESIZE_EDGE and SP_INPUT_INTERRUPTED and keeps it valid until the callback returns; view is the
// web view that a delivered press or release reached, and 0 for other input or another result.
func inputDelivered(context uintptr, result int32, held *spInputHeld, view uintptr) {
	handle := handles.Handle(context)
	done := handle.Value().(func(platform.PointerResult, platform.ButtonHeld, uintptr))
	handle.Delete()
	switch result {
	case spInputDelivered:
		done(platform.PointerDelivered, platform.ButtonHeld{}, view)
	case spInputInactive:
		done(platform.PointerInactive, platform.ButtonHeld{}, 0)
	case spInputUnreceived:
		done(platform.PointerUnreceived, platform.ButtonHeld{}, 0)
	case spInputButtonHeld:
		done(platform.PointerButtonHeld, buttonHeld(held), 0)
	case spInputPressOpen:
		done(platform.PointerPressOpen, platform.ButtonHeld{}, 0)
	case spInputPointerHeld:
		done(platform.PointerHeld, pointerHeld(held), 0)
	case spInputResizeEdge:
		done(platform.PointerResizeEdge, heldText(held, "SP_INPUT_RESIZE_EDGE without its message"), 0)
	case spInputInterrupted:
		done(platform.PointerInterrupted, heldText(held, "SP_INPUT_INTERRUPTED without its message"), 0)
	case spInputRejected:
		done(platform.PointerRejected, heldText(held, "SP_INPUT_REJECTED without its reason"), 0)
	default:
		panic(fmt.Sprintf("sp_input_pointer_then reported the unknown result %d", result))
	}
}

// buttonHeld reads sp_input_held. When pid is -1, there is no frontmost application. A notification of this result without a
// state is a contract violation of the library, so it stops and names the violation.
func buttonHeld(held *spInputHeld) platform.ButtonHeld {
	if held == nil {
		panic("sp_input_pointer_then reported SP_INPUT_BUTTON_HELD without its state")
	}
	result := platform.ButtonHeld{Mask: held.mask}
	if held.pid >= 0 {
		result.Frontmost = &platform.FrontmostApplication{PID: int(held.pid), BundleIdentifier: goString(held.bundleIdentifier)}
	}
	return result
}

// pointerHeld reads the pointer and the reason of sp_input_held. A notification of SP_INPUT_POINTER_HELD without them is a
// contract violation of the library, so it stops and names the violation.
func pointerHeld(held *spInputHeld) platform.ButtonHeld {
	if held == nil || held.pointer == nil || held.reason == nil {
		panic("sp_input_pointer_then reported SP_INPUT_POINTER_HELD without its pointer and reason")
	}
	return platform.ButtonHeld{Pointer: goString(held.pointer), Reason: goString(held.reason)}
}

// heldText reads the reason of sp_input_held: the message of an SP_INPUT_RESIZE_EDGE or SP_INPUT_INTERRUPTED refusal or the
// reason of an SP_INPUT_REJECTED refusal. A notification without it is a contract violation of the library, so it stops and names
// the violation, which missing states.
func heldText(held *spInputHeld, missing string) platform.ButtonHeld {
	if held == nil || held.reason == nil {
		panic("sp_input_pointer_then reported " + missing)
	}
	return platform.ButtonHeld{Reason: goString(held.reason)}
}

// ActivateWindow makes the window the key window of an application that answers as active, without activating the application,
// and then calls done when the web views of the window applied the active state or an event ended the wait.
func (implementation) ActivateWindow(window platform.Window, x, y float64, done func(error)) error {
	activateWindowAt(uintptr(window), x, y, uintptr(handles.NewHandle(done)))
	return nil
}

// inputActivated is the callback input_activated.
func inputActivated(context uintptr, result int32, frontmost *byte) {
	handle := handles.Handle(context)
	done := handle.Value().(func(error))
	handle.Delete()
	name := "unknown"
	if frontmost != nil {
		name = goString(frontmost)
	}
	done(activationResult(result, name))
}

// activationResult converts the activation result into an error that states the stopped stage and the frontmost application
// (docs/spec/exposure.md#methods).
func activationResult(result int32, frontmost string) error {
	switch result {
	case spActivateDone:
		return nil
	case spActivateNotKey:
		return fmt.Errorf("the window did not become key; the frontmost application is %s", frontmost)
	case spActivatePending:
		return fmt.Errorf("the webviews did not apply the active state; the frontmost application is %s", frontmost)
	case spActivateLost:
		return fmt.Errorf("the window lost activation before the webviews applied the active state; the frontmost application is %s", frontmost)
	default:
		return errors.New("the window cannot be activated")
	}
}

// InjectKey delivers key input to the window and returns the reason that the library judged for a refusal. When text is
// empty, it types key.
func (implementation) InjectKey(window platform.Window, key, text string, modifiers uint, down bool) (platform.PointerResult, string, error) {
	if err := withoutNul("key input: the key name", key); err != nil {
		return platform.PointerRejected, "", err
	}
	if err := withoutNul("key input: the text", text); err != nil {
		return platform.PointerRejected, "", err
	}
	var typed *byte
	if text != "" {
		typed = strdup(text)
		if typed == nil {
			return platform.PointerRejected, "", errors.New("key input: no memory for the copy of the text")
		}
		defer free(unsafe.Pointer(typed))
	}
	// The library sets the reason to a static text that stays valid, an empty text for a delivered key.
	var reason *byte
	result := mainSpInputKey(uintptr(window), key, typed, uint32(modifiers), down, &reason)
	if reason == nil {
		return platform.PointerRejected, "", errors.New("key input: main_sp_input_key answered without its reason")
	}
	switch result {
	case spInputDelivered:
		return platform.PointerDelivered, "", nil
	case spInputInactive:
		return platform.PointerInactive, goString(reason), nil
	default:
		return platform.PointerRejected, goString(reason), nil
	}
}

// VirtualKeyEnd ends the virtual key window with the reason of its ender; the native side is idempotent and keeps the reason.
func (implementation) VirtualKeyEnd(reason string) error {
	if err := withoutNul("virtual key end: the reason", reason); err != nil {
		return err
	}
	mainSpInputVirtualEnd(reason)
	return nil
}

// spInputTextUnmark is SP_INPUT_TEXT_UNMARK of sp_input_text_phase (input_inject.h), the step that takes no text.
const spInputTextUnmark = 2

// InjectText gives one step of a composition to the focus of window: an image region or a web view (input_inject.h
// sp_input_text). The answer carries no reason: the library writes the reason of a refusal to the application log.
func (implementation) InjectText(window platform.Window, phase int, text string, selectionStart, selectionLength, replacementStart,
	replacementLength int) (platform.PointerResult, error) {
	var typed *byte
	if phase != spInputTextUnmark {
		if err := withoutNul("text input: the text", text); err != nil {
			return platform.PointerRejected, err
		}
		typed = strdup(text)
		if typed == nil {
			return platform.PointerRejected, errors.New("text input: no memory for the copy of the text")
		}
		defer free(unsafe.Pointer(typed))
	}
	result := mainSpInputText(uintptr(window), int32(phase), typed, int64(selectionStart), int64(selectionLength),
		int64(replacementStart), int64(replacementLength))
	return textDelivery(result), nil
}

// textDelivery is the delivery of a result of sp_input_text. An unknown result is a contract violation of the library, which
// stops and names the violation.
func textDelivery(result int32) platform.PointerResult {
	switch result {
	case spInputDelivered:
		return platform.PointerDelivered
	case spInputInactive:
		return platform.PointerInactive
	case spInputRejected:
		return platform.PointerRejected
	default:
		panic(fmt.Sprintf("sp_input_text answered the unknown result %d", result))
	}
}
