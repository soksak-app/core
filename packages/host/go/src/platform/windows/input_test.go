//go:build windows

package windows

import (
	"encoding/json"
	"fmt"
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// An injection is a step of the UI thread, and the delivery of an earlier injection comes in a later step, when the DevTools protocol
// completes its call, so an injection returns without waiting for that delivery; the input queue of the web view orders the calls
// (docs/spec/exposure.md#named-pointers).
// contract: endpoint.input.pointer-injection-does-not-wait-for-earlier-delivery
func TestAnInjectionReturnsBeforeTheDeliveryOfTheInjectionBeforeIt(t *testing.T) {
	const window = 0x5EF1
	protocol := keyboardTestWebview(t, window)
	savedRecord := platform.RecordNative
	platform.RecordNative = func(string, string, map[string]any) {}
	t.Cleanup(func() { platform.RecordNative, virtualKey = savedRecord, nil })
	var results []platform.PointerResult
	done := func(result platform.PointerResult, _ platform.ButtonHeld, _ uintptr) {
		results = append(results, result)
	}
	// The second injection returns while the first is not delivered: its return is the event. An injection that waits for the
	// delivery never returns, because the delivery comes in a later step of the same thread, and the runner reports the stop.
	for _, phase := range []int{phaseMove, phaseScroll} {
		if err := (implementation{}).InjectPointer(window, "main", 10, 10, phase, 0, 0, 0, 1, done); err != nil {
			t.Fatal(err)
		}
	}
	if len(results) != 0 {
		t.Fatalf("the injections answered %v before any delivery", results)
	}
	completeAll(protocol)
	if want := []platform.PointerResult{platform.PointerDelivered, platform.PointerDelivered}; !reflect.DeepEqual(results, want) {
		t.Fatalf("the injections answered %v, want each its own delivery once", results)
	}
}

// On Windows an injected press goes at once to the input queue of the web view under its point, and its release to the web view of
// the press, so the web view that a delivered press or release reached is the web view whose queue delivered it; an input that was
// not delivered and an input other than a press or a release answer no web view.
// contract: input.pointer.attributes-the-press-to-the-view-it-reached
func TestADeliveredPressAnswersTheViewThatItReached(t *testing.T) {
	for _, c := range []struct {
		phase int
		err   error
		want  uintptr
	}{
		{phasePress, nil, 0x77},
		{phaseRelease, nil, 0x77},
		{phasePress, errInputTimedOut, 0},
		{phaseRelease, fmt.Errorf("Input.dispatchMouseEvent: refused"), 0},
		{phaseMove, nil, 0},
		{phaseScroll, nil, 0},
	} {
		if got := reachedView(c.phase, c.err, 0x77); got != c.want {
			t.Errorf("the phase %d with the delivery %v answered the web view %#x, want %#x", c.phase, c.err, got, c.want)
		}
	}
}

// Activation asks the system for the foreground, which the system refuses a process that is not in front; the refusal is recorded,
// and a foreground that the system gave is not.
// contract: platform.windows.input.refused-foreground-is-recorded
func TestARefusedForegroundIsRecordedAndAGivenOneIsNot(t *testing.T) {
	captureNativeRecords()
	from := recordCount()
	foregroundAsked(true)
	foregroundAsked(false)
	nativeRecords.Lock()
	var texts []any
	for _, record := range nativeRecords.all[from:] {
		if record.event == "native.record.info" && record.fields["where"] == "activation" {
			texts = append(texts, record.fields["text"])
		}
	}
	nativeRecords.Unlock()
	if want := []any{"the system refused the foreground"}; fmt.Sprint(texts) != fmt.Sprint(want) {
		t.Fatalf("activation records %v, want %v", texts, want)
	}
}

// moveTo moves the pointer of the system to the screen pixel point through SendInput, with extra as the extra information of the
// input: the mark of diagnostics.input.person makes it the move of a person, and any other value a move that another program sends.
func moveTo(t *testing.T, point [2]int32, extra uintptr) {
	t.Helper()
	screen := virtualScreen()
	if screen.width <= 0 || screen.height <= 0 {
		t.Fatal("the virtual desktop has no size")
	}
	// The system maps the coordinate n to the pixel n * length / 65536, rounded down, so the pixel takes the quotient rounded up.
	absolute := func(offset, length int32) int32 {
		return int32(min(max((int64(offset)*65536+int64(length)-1)/int64(length), 0), 65535))
	}
	input := personPressInput{kind: 0, dx: absolute(point[0]-screen.left, screen.width), dy: absolute(point[1]-screen.top, screen.height),
		flags: 0x0001 | 0x4000 | 0x8000, extra: extra} // INPUT_MOUSE; MOUSEEVENTF_MOVE | MOUSEEVENTF_VIRTUALDESK | MOUSEEVENTF_ABSOLUTE
	if sent, _, err := procSendInput.Call(1, uintptr(unsafe.Pointer(&input)), unsafe.Sizeof(input)); sent != 1 {
		t.Fatalf("SendInput refused the move to %v: %v", point, err)
	}
}

// virtualScreen reads the rectangle of every display in pixels.
func virtualScreen() struct{ left, top, width, height int32 } {
	metric := func(index uintptr) int32 {
		// default: GetSystemMetrics answers 0 when it fails and sets no error; a size of 0 fails the caller.
		value, _, _ := procGetSystemMetrics.Call(index)
		return int32(value)
	}
	return struct{ left, top, width, height int32 }{metric(76), metric(77), metric(78), metric(79)} // SM_XVIRTUALSCREEN .. SM_CYVIRTUALSCREEN
}

// A move of a person ends the open synthetic press of a window: the web view receives the release with no button at the point of
// the last drag, the interruption is recorded, and the next drag answers 1013 with the message that names the move and the point of
// the release, once. A move that another program sends without the mark of a person ends nothing (docs/spec/exposure.md#named-pointers).
// contract: endpoint.input.interruption
func TestAPersonsInputEndsTheSyntheticGesture(t *testing.T) {
	holdDesktop(t)
	switch input := inputDesktop(); {
	case input.err != nil:
		t.Fatalf("the input of the system reaches the windows of this session only while the desktop Default takes the input, and the input desktop is one that this user cannot open (%v): unlock the session and end its screen saver",
			input.err)
	case input.name != "Default":
		t.Fatalf("the input of the system reaches the windows of this session only while the desktop Default takes the input, and the input desktop is %q: unlock the session and end its screen saver", input.name)
	}
	captureNativeRecords()
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	var window uintptr
	onUI(t, func() { window = shownTestWindow(t) })
	protocol := keyboardTestWebview(t, window)
	t.Cleanup(func() { onUI(t, func() { virtualKey = nil }) })
	placeInBand(t, window, hwndTopmost)
	t.Cleanup(func() { placeInBand(t, window, hwndNoTopmost) })
	var cursor [2]int32
	if got, _, err := procGetCursorPos.Call(uintptr(unsafe.Pointer(&cursor))); got == 0 {
		t.Fatalf("the place of the cursor: %v", err)
	}
	// The cursor goes back where it was, so the test leaves the desktop as it found it.
	t.Cleanup(func() { moveTo(t, cursor, 0) })

	type answer struct {
		result platform.PointerResult
		held   platform.ButtonHeld
	}
	answers := make(chan answer, 1)
	completed := 0
	// inject injects a pointer input of the pointer a with the left button on the UI thread, completes the protocol calls that it
	// sent and returns its answer.
	inject := func(phase int, x, y float64) answer {
		t.Helper()
		onUI(t, func() {
			err := (implementation{}).InjectPointer(platform.Window(window), "a", x, y, phase, 0, 0, 0, 1,
				func(result platform.PointerResult, held platform.ButtonHeld, _ uintptr) {
					answers <- answer{result, held}
				})
			if err != nil {
				t.Error(err)
				return
			}
			for ; completed < len(protocol.completes); completed++ {
				protocol.completes[completed](nil)
			}
		})
		// Each input answers in the task that injected it or in the completion of its call, which the task ran.
		return <-answers
	}
	if got := inject(phasePress, 10, 20); got.result != platform.PointerDelivered {
		t.Fatalf("the press answered %+v, want delivered", got)
	}
	if got := inject(phaseDrag, 30, 40); got.result != platform.PointerDelivered {
		t.Fatalf("the drag answered %+v, want delivered", got)
	}

	center := windowCenter(t, window)
	other, person := [2]int32{center[0] - 40, center[1] - 30}, [2]int32{center[0] + 20, center[1] + 10}
	from := recordCount()
	// The move without the mark comes first: had it ended the gesture, the record would name its point.
	moveTo(t, other, 0)
	moveTo(t, person, personMark)
	index := waitRecord(t, from, "of the interruption", func(record nativeRecord) bool {
		return record.event == "native.record.info" && record.fields["where"] == "input inject"
	})
	local := person
	if done, _, err := procScreenToClient.Call(window, uintptr(unsafe.Pointer(&local))); done == 0 {
		t.Fatalf("the point %v in the window %#x: %v", person, window, err)
	}
	scale, err := windowScale(window)
	if err != nil {
		t.Fatal(err)
	}
	message := fmt.Sprintf("a person's move at (%g, %g) in the window of the gesture ended the synthetic gesture of pointer a, whose press was released at (30, 40)",
		float64(local[0])/scale, float64(local[1])/scale)
	nativeRecords.Lock()
	record := nativeRecords.all[index]
	nativeRecords.Unlock()
	var fields map[string]any
	if text, _ := record.fields["text"].(string); json.Unmarshal([]byte(text), &fields) != nil {
		t.Fatalf("the interruption record holds %q, want a JSON object", record.fields["text"])
	}
	if want := map[string]any{"kind": "interruption", "pointer": "a", "button": 0.0, "message": message}; !reflect.DeepEqual(fields, want) {
		t.Fatalf("the interruption record is %v, want %v", fields, want)
	}
	if record.level != "info" {
		t.Fatalf("the interruption record is at %s, want info", record.level)
	}

	var release map[string]any
	onUI(t, func() {
		last := protocol.calls[len(protocol.calls)-1]
		release = params(t, last)
		if last.method != "Input.dispatchMouseEvent" {
			t.Errorf("the last call is %s, want the release of the press", last.method)
		}
		for ; completed < len(protocol.completes); completed++ {
			protocol.completes[completed](nil)
		}
	})
	if want := map[string]any{"type": "mouseReleased", "x": 30.0, "y": 40.0, "button": "none", "buttons": 0.0, "clickCount": 0.0}; !reflect.DeepEqual(release, want) {
		t.Fatalf("the web view received %v, want %v", release, want)
	}
	if got := inject(phaseDrag, 50, 60); got.result != platform.PointerInterrupted || got.held.Reason != message {
		t.Fatalf("the drag after the move of the person answered %+v, want PointerInterrupted with %q", got, message)
	}
	if got := inject(phaseRelease, 50, 60); got.result != platform.PointerRejected {
		t.Fatalf("the release after the answered interruption answered %+v, want rejected: the interruption answers once", got)
	}
}
