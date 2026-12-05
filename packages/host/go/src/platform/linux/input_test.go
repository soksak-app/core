//go:build linux

package linux

import (
	"sync"
	"testing"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// text is a NUL-terminated copy of value in Go memory, which a test passes where the library passes a borrowed text.
func text(value string) *byte {
	bytes := append([]byte(value), 0)
	return &bytes[0]
}

// An injection is a step of the main thread, and the delivery of an earlier injection comes in a later step, so an injection
// returns without waiting for that delivery; the native library orders the injections (docs/spec/exposure.md#named-pointers).
// contract: endpoint.input.pointer-injection-does-not-wait-for-earlier-delivery
func TestAnInjectionReturnsBeforeTheDeliveryOfTheInjectionBeforeIt(t *testing.T) {
	savedInject, savedCopy := injectPointer, strdup
	t.Cleanup(func() { injectPointer, strdup = savedInject, savedCopy })
	strdup = text
	var mu sync.Mutex
	var given []uintptr
	injectPointer = func(_ uintptr, _ *byte, _, _ float64, _, _ int32, _, _ float64, _ int32, handle uintptr) {
		mu.Lock()
		defer mu.Unlock()
		given = append(given, handle)
	}
	var results []platform.PointerResult
	done := func(result platform.PointerResult, _ platform.ButtonHeld, _ uintptr) {
		mu.Lock()
		defer mu.Unlock()
		results = append(results, result)
	}
	if err := (implementation{}).InjectPointer(1, "main", 10, 10, 1, 0, 0, 0, 1, done); err != nil {
		t.Fatal(err)
	}
	// The second injection returns while the first is not delivered: its return is the event. An injection that waits for the
	// delivery never returns, and the runner reports the stop.
	if err := (implementation{}).InjectPointer(1, "main", 10, 10, 3, 0, 0, 0, 1, done); err != nil {
		t.Fatal(err)
	}
	mu.Lock()
	handlesGiven := append([]uintptr(nil), given...)
	mu.Unlock()
	if len(handlesGiven) != 2 {
		t.Fatalf("the library received %d injections, want 2", len(handlesGiven))
	}
	inputDelivered(handlesGiven[0], spInputDelivered, nil, 0)
	inputDelivered(handlesGiven[1], spInputInactive, nil, 0)
	mu.Lock()
	defer mu.Unlock()
	if len(results) != 2 || results[0] != platform.PointerDelivered || results[1] != platform.PointerInactive {
		t.Fatalf("the injections answered %v, want each its own delivery once", results)
	}
}

// contract: input.pointer.attributes-the-press-to-the-view-it-reached
func TestADeliveredPressAnswersTheViewThatItReached(t *testing.T) {
	// sp_input_pointer_then answers SP_INPUT_DELIVERED with the web view that the press reached, and another result and a
	// delivery without a web view with none.
	for _, c := range []struct {
		result int32
		view   uintptr
		want   platform.PointerResult
		got    uintptr
	}{
		{spInputDelivered, 0x77, platform.PointerDelivered, 0x77},
		{spInputUnreceived, 0x77, platform.PointerUnreceived, 0},
		{spInputDelivered, 0, platform.PointerDelivered, 0},
	} {
		var result platform.PointerResult
		var view uintptr = 1
		handle := handles.NewHandle(func(r platform.PointerResult, _ platform.ButtonHeld, v uintptr) { result, view = r, v })
		inputDelivered(uintptr(handle), c.result, nil, c.view)
		if result != c.want || view != c.got {
			t.Fatalf("result %d with view %#x answered %v with view %#x, want %v with %#x", c.result, c.view, result, view, c.want, c.got)
		}
	}
}

// refusal delivers result with the reason message and returns the answer of the host.
func refusal(result int32, message string) (platform.PointerResult, platform.ButtonHeld) {
	var answered platform.PointerResult
	var held platform.ButtonHeld
	handle := handles.NewHandle(func(got platform.PointerResult, state platform.ButtonHeld, _ uintptr) { answered, held = got, state })
	inputDelivered(uintptr(handle), result, &spInputHeld{pid: -1, reason: text(message)}, 0)
	return answered, held
}

// A press on a resize edge of the window is refused by the library with a message that names the point and the edge, and the
// host answers that message unchanged (docs/spec/exposure.md#methods).
// contract: endpoint.input.resize-edge-refusal
func TestAResizeEdgeRefusalCarriesTheMessageOfTheLibrary(t *testing.T) {
	message := "the point (200, 299) lies on the bottom resize edge of the window; the synthetic press was not delivered"
	if result, held := refusal(spInputResizeEdge, message); result != platform.PointerResizeEdge || held.Reason != message {
		t.Fatalf("the refusal answered %v with %+v, want PointerResizeEdge with the message %q", result, held, message)
	}
}

// A drag or a release of a gesture that the press of a person ended is refused by the library with a message that names that
// press and the point where the gesture was released, and the host answers that message unchanged
// (docs/spec/exposure.md#named-pointers).
// contract: endpoint.input.interruption
func TestAnInterruptionCarriesTheMessageOfTheLibrary(t *testing.T) {
	message := "a person's down of the left button at (100, 80) in the window of the gesture ended the synthetic gesture of pointer a, whose press was released at (60, 50)"
	if result, held := refusal(spInputInterrupted, message); result != platform.PointerInterrupted || held.Reason != message {
		t.Fatalf("the interruption answered %v with %+v, want PointerInterrupted with the message %q", result, held, message)
	}
}

// A pointer input that the library refuses carries the reason of the refusal, and the host answers it in its error
// (docs/spec/exposure.md#methods).
// contract: endpoint.input.rejection-reason
func TestARefusalCarriesTheReasonOfTheLibrary(t *testing.T) {
	message := "no open press of the pointer and button in the window"
	if result, held := refusal(spInputRejected, message); result != platform.PointerRejected || held.Reason != message {
		t.Fatalf("the refusal answered %v with %+v, want PointerRejected with the reason %q", result, held, message)
	}
}

// A key that the library refuses carries the reason that the library judged, and a delivered key carries none
// (docs/spec/exposure.md#methods).
// contract: endpoint.input.rejection-reason
func TestARefusedKeyCarriesTheReasonOfTheLibrary(t *testing.T) {
	saved := mainSpInputKey
	t.Cleanup(func() { mainSpInputKey = saved })
	answer, why := int32(spInputRejected), text("unknown key name")
	mainSpInputKey = func(_ uintptr, _ string, _ *byte, _ uint32, _ bool, reason **byte) int32 {
		*reason = why
		return answer
	}
	result, reason, err := (implementation{}).InjectKey(1, "nokey", "", 0, true)
	if err != nil || result != platform.PointerRejected || reason != "unknown key name" {
		t.Fatalf("the refused key answered %v, %q, %v, want PointerRejected with the reason %q", result, reason, err, "unknown key name")
	}
	answer, why = int32(spInputDelivered), text("")
	result, reason, err = (implementation{}).InjectKey(1, "a", "", 0, true)
	if err != nil || result != platform.PointerDelivered || reason != "" {
		t.Fatalf("the delivered key answered %v, %q, %v, want PointerDelivered without a reason", result, reason, err)
	}
}

// A step of a composition answers the result of the library. sp_input_text answers no reason, so the library writes the reason
// of a refusal to the application log.
// contract: endpoint.input.rejection-reason
func TestARefusedCompositionStepAnswersTheRefusalOfTheLibrary(t *testing.T) {
	saved := mainSpInputText
	t.Cleanup(func() { mainSpInputText = saved })
	for answer, want := range map[int32]platform.PointerResult{
		spInputDelivered: platform.PointerDelivered,
		spInputInactive:  platform.PointerInactive,
		spInputRejected:  platform.PointerRejected,
	} {
		mainSpInputText = func(uintptr, int32, *byte, int64, int64, int64, int64) int32 { return answer }
		result, err := (implementation{}).InjectText(1, spInputTextUnmark, "", 0, 0, -1, 0)
		if err != nil || result != want {
			t.Fatalf("the library answer %d gave %v, %v, want %v", answer, result, err, want)
		}
	}
}
