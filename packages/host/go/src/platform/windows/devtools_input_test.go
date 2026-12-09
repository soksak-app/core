package windows

import (
	"encoding/json"
	"errors"
	"math"
	"reflect"
	"strings"
	"testing"
	"time"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// params reads the JSON of a call as the protocol receives it.
func params(t *testing.T, call devToolsCall) map[string]any {
	t.Helper()
	var read map[string]any
	if err := json.Unmarshal([]byte(call.params), &read); err != nil {
		t.Fatal(err)
	}
	return read
}

// contract: platform.windows.input.pointer-phase-becomes-mouse-event
func TestAPointerPhaseBecomesItsMouseEvent(t *testing.T) {
	for _, test := range []struct {
		name          string
		phase, button int
		open          [2]bool
		want          map[string]any
	}{
		{"move", phaseMove, 0, [2]bool{}, map[string]any{"type": "mouseMoved", "x": 10.5, "y": 20.0, "button": "none", "buttons": 0.0, "clickCount": 0.0}},
		{"press", phasePress, 0, [2]bool{}, map[string]any{"type": "mousePressed", "x": 10.5, "y": 20.0, "button": "left", "buttons": 1.0, "clickCount": 2.0}},
		{"right press", phasePress, 1, [2]bool{}, map[string]any{"type": "mousePressed", "x": 10.5, "y": 20.0, "button": "right", "buttons": 2.0, "clickCount": 2.0}},
		{"drag", phaseDrag, 0, [2]bool{true, false}, map[string]any{"type": "mouseMoved", "x": 10.5, "y": 20.0, "button": "left", "buttons": 1.0, "clickCount": 0.0}},
		{"release", phaseRelease, 0, [2]bool{true, false}, map[string]any{"type": "mouseReleased", "x": 10.5, "y": 20.0, "button": "left", "buttons": 0.0, "clickCount": 2.0}},
		{"release with another button held", phaseRelease, 0, [2]bool{true, true}, map[string]any{"type": "mouseReleased", "x": 10.5, "y": 20.0, "button": "left", "buttons": 2.0, "clickCount": 2.0}},
		{"move with a held button", phaseMove, 0, [2]bool{true, false}, map[string]any{"type": "mouseMoved", "x": 10.5, "y": 20.0, "button": "none", "buttons": 1.0, "clickCount": 0.0}},
		{"scroll", phaseScroll, 0, [2]bool{}, map[string]any{"type": "mouseWheel", "x": 10.5, "y": 20.0, "button": "none", "buttons": 0.0, "clickCount": 0.0, "deltaX": 3.0, "deltaY": -4.0}},
	} {
		t.Run(test.name, func(t *testing.T) {
			state := pressState{open: test.open}
			call, result := state.call("main", 10.5, 20, test.phase, test.button, 3, -4, 2)
			if result != platform.PointerDelivered {
				t.Fatalf("result %v", result)
			}
			if call.method != "Input.dispatchMouseEvent" {
				t.Fatalf("method %s", call.method)
			}
			if got := params(t, call); !reflect.DeepEqual(got, test.want) {
				t.Fatalf("params %v, want %v", got, test.want)
			}
		})
	}
}

// contract: platform.windows.input.pointer-breaking-press-rules-is-not-sent
func TestAPointerThatBreaksThePressRulesIsNotSent(t *testing.T) {
	for _, test := range []struct {
		name                  string
		phase, button, clicks int
		open                  [2]bool
		want                  platform.PointerResult
	}{
		{"a second press of a button", phasePress, 0, 1, [2]bool{true, false}, platform.PointerPressOpen},
		{"a drag with no press", phaseDrag, 0, 0, [2]bool{}, platform.PointerRejected},
		{"a release with no press", phaseRelease, 0, 1, [2]bool{}, platform.PointerRejected},
		{"a click count of 0", phasePress, 0, 0, [2]bool{}, platform.PointerRejected},
		{"a click count of 4", phasePress, 0, 4, [2]bool{}, platform.PointerRejected},
		{"an unknown phase", 5, 0, 1, [2]bool{}, platform.PointerRejected},
		{"an unknown button", phasePress, 2, 1, [2]bool{}, platform.PointerRejected},
	} {
		t.Run(test.name, func(t *testing.T) {
			state := pressState{open: test.open}
			if _, result := state.call("main", 1, 1, test.phase, test.button, 0, 0, test.clicks); result != test.want {
				t.Fatalf("result %v, want %v", result, test.want)
			}
		})
	}
}

// A delivered release ends an open press, and a press that did not arrive leaves none open.
// contract: platform.windows.input.only-delivered-pointer-changes-press
func TestOnlyADeliveredPointerChangesThePress(t *testing.T) {
	var state pressState
	state.delivered("main", phasePress, 1)
	if state.open != [2]bool{false, true} || state.holder != "main" {
		t.Fatalf("after a press %v of %q", state.open, state.holder)
	}
	state.delivered("main", phaseDrag, 1)
	if state.open != [2]bool{false, true} {
		t.Fatalf("after a drag %v", state.open)
	}
	state.delivered("main", phaseRelease, 1)
	if state.open != [2]bool{} || state.holder != "" {
		t.Fatalf("after a release %v of %q", state.open, state.holder)
	}
}

// A page has one mouse pointer: while one pointer holds a press, the move, press, drag and release of another pointer are not sent,
// its scroll is sent, and after the release the other pointer presses.
// contract: platform.windows.input.pointer-held-by-another-pointer
func TestAnotherPointerWaitsForTheReleaseOfAPage(t *testing.T) {
	var state pressState
	state.delivered("a", phasePress, 0)
	for _, phase := range []int{phaseMove, phasePress, phaseDrag, phaseRelease} {
		if _, result := state.call("b", 1, 1, phase, 1, 0, 0, 1); result != platform.PointerHeld {
			t.Fatalf("phase %d of another pointer: result %v, want PointerHeld", phase, result)
		}
	}
	if _, result := state.call("b", 1, 1, phaseScroll, 0, 0, 3, 1); result != platform.PointerDelivered {
		t.Fatalf("scroll of another pointer: result %v", result)
	}
	if _, result := state.call("a", 1, 1, phaseDrag, 0, 0, 0, 1); result != platform.PointerDelivered {
		t.Fatalf("drag of the holder: result %v", result)
	}
	state.delivered("a", phaseRelease, 0)
	if _, result := state.call("b", 1, 1, phasePress, 0, 0, 0, 1); result != platform.PointerDelivered {
		t.Fatalf("press of another pointer after the release: result %v", result)
	}
}

// contract: platform.windows.input.key-becomes-key-event
func TestAKeyBecomesItsKeyEvent(t *testing.T) {
	for _, test := range []struct {
		name      string
		key, text string
		modifiers uint
		down      bool
		want      map[string]any
	}{
		{"a letter", "a", "", 0, true, map[string]any{"type": "keyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65.0, "text": "a", "unmodifiedText": "a", "modifiers": 0.0}},
		{"a letter up", "a", "", 0, false, map[string]any{"type": "keyUp", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65.0, "modifiers": 0.0}},
		{"a digit", "7", "", 0, true, map[string]any{"type": "keyDown", "key": "7", "code": "Digit7", "windowsVirtualKeyCode": 55.0, "text": "7", "unmodifiedText": "7", "modifiers": 0.0}},
		{"Enter types a return", "Enter", "", 0, true, map[string]any{"type": "keyDown", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13.0, "text": "\r", "unmodifiedText": "\r", "modifiers": 0.0}},
		{"Space types a space", "Space", "", 0, true, map[string]any{"type": "keyDown", "key": " ", "code": "Space", "windowsVirtualKeyCode": 32.0, "text": " ", "unmodifiedText": " ", "modifiers": 0.0}},
		{"an arrow types nothing", "ArrowLeft", "", 0, true, map[string]any{"type": "rawKeyDown", "key": "ArrowLeft", "code": "ArrowLeft", "windowsVirtualKeyCode": 37.0, "modifiers": 0.0}},
		{"Control types nothing", "c", "", 2, true, map[string]any{"type": "rawKeyDown", "key": "c", "code": "KeyC", "windowsVirtualKeyCode": 67.0, "modifiers": 2.0}},
		{"each modifier has its bit", "c", "", 1 | 2 | 4 | 8, true, map[string]any{"type": "rawKeyDown", "key": "c", "code": "KeyC", "windowsVirtualKeyCode": 67.0, "modifiers": 15.0}},
		{"Control and A select the page", "a", "", 2, true, map[string]any{"type": "rawKeyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65.0, "modifiers": 2.0}},
		{"Command and A go down as Meta", "a", "", 8, true, map[string]any{"type": "rawKeyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65.0, "modifiers": 4.0}},
		{"Shift keeps the text", "A", "", 1, true, map[string]any{"type": "keyDown", "key": "A", "code": "KeyA", "windowsVirtualKeyCode": 65.0, "text": "A", "unmodifiedText": "A", "modifiers": 8.0}},
		{"a given text is typed", "a", "한", 4, true, map[string]any{"type": "keyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65.0, "text": "한", "unmodifiedText": "한", "modifiers": 1.0}},
		{"a character without a key", "한", "", 0, true, map[string]any{"type": "keyDown", "key": "한", "text": "한", "unmodifiedText": "한", "modifiers": 0.0}},
	} {
		t.Run(test.name, func(t *testing.T) {
			call, result := keyCall(test.key, test.text, test.modifiers, test.down)
			if result != platform.PointerDelivered {
				t.Fatalf("result %v", result)
			}
			if call.method != "Input.dispatchKeyEvent" {
				t.Fatalf("method %s", call.method)
			}
			if got := params(t, call); !reflect.DeepEqual(got, test.want) {
				t.Fatalf("params %v, want %v", got, test.want)
			}
		})
	}
}

// contract: platform.windows.input.key-without-name-or-character-is-not-sent
func TestAKeyThatIsNoNameAndNoCharacterIsNotSent(t *testing.T) {
	for _, key := range []string{"", "Enterr", "ab"} {
		if _, result := keyCall(key, "", 0, true); result != platform.PointerRejected {
			t.Fatalf("key %q: result %v", key, result)
		}
	}
}

// textStep is one call of a step of input.text: its method and its parameters.
type textStep struct {
	method string
	params map[string]any
}

// textSteps reads the calls of a step of input.text.
func textSteps(t *testing.T, calls []devToolsCall) []textStep {
	t.Helper()
	steps := []textStep{}
	for _, call := range calls {
		steps = append(steps, textStep{call.method, params(t, call)})
	}
	return steps
}

// contract: platform.windows.input.text-step-becomes-composition-call
func TestAStepOfACompositionBecomesItsCompositionCall(t *testing.T) {
	calls, marked, result := textCalls(textMark, "한", 0, 1, -1, 0, "")
	want := []textStep{{"Input.imeSetComposition", map[string]any{"text": "한", "selectionStart": 0.0, "selectionEnd": 1.0}}}
	if result != platform.PointerDelivered || marked != "한" || !reflect.DeepEqual(textSteps(t, calls), want) {
		t.Fatalf("a mark gave %v %q %v, want %v", textSteps(t, calls), marked, result, want)
	}
	calls, marked, result = textCalls(textInsert, "한", 0, 0, -1, 0, "하")
	want = []textStep{{"Input.insertText", map[string]any{"text": "한"}}}
	if result != platform.PointerDelivered || marked != "" || !reflect.DeepEqual(textSteps(t, calls), want) {
		t.Fatalf("an insert gave %v %q %v, want %v", textSteps(t, calls), marked, result, want)
	}
	calls, marked, result = textCalls(textInsert, "😀", 0, 0, 1, 2, "")
	want = []textStep{
		{"Input.imeSetComposition", map[string]any{"text": "😀", "selectionStart": 2.0, "selectionEnd": 2.0, "replacementStart": 1.0, "replacementEnd": 3.0}},
		{"Input.insertText", map[string]any{"text": "😀"}},
	}
	if result != platform.PointerDelivered || marked != "" || !reflect.DeepEqual(textSteps(t, calls), want) {
		t.Fatalf("an insert over a range gave %v %q %v, want %v", textSteps(t, calls), marked, result, want)
	}
	calls, marked, result = textCalls(textUnmark, "", 0, 0, -1, 0, "하")
	want = []textStep{{"Input.insertText", map[string]any{"text": "하"}}}
	if result != platform.PointerDelivered || marked != "" || !reflect.DeepEqual(textSteps(t, calls), want) {
		t.Fatalf("an unmark gave %v %q %v, want %v", textSteps(t, calls), marked, result, want)
	}
	if calls, marked, result := textCalls(textUnmark, "", 0, 0, -1, 0, ""); len(calls) != 0 || marked != "" || result != platform.PointerDelivered {
		t.Fatalf("an unmark without marked text gave %v %q %v", calls, marked, result)
	}
}

// contract: platform.windows.input.text-step-outside-its-text-is-not-sent
func TestAStepOfACompositionOutsideItsTextIsNotSent(t *testing.T) {
	for _, step := range []struct {
		phase, start, length, replacementStart, replacementLength int
	}{
		{textMark, 0, 2, -1, 0},
		{textMark, -1, 0, -1, 0},
		{textMark, 0, 0, 0, -1},
		{3, 0, 0, -1, 0},
	} {
		calls, marked, result := textCalls(step.phase, "한", step.start, step.length, step.replacementStart, step.replacementLength, "하")
		if result != platform.PointerRejected || len(calls) != 0 || marked != "하" {
			t.Fatalf("%+v gave %v %q %v", step, calls, marked, result)
		}
	}
}

// mockProtocol holds the calls of a queue, which end when the test completes them, and the waits of a queue.
type mockProtocol struct {
	calls     []devToolsCall
	completes []func(error)
	refuse    error
	timers    []func()
}

func (f *mockProtocol) send(call devToolsCall, complete func(error)) error {
	if f.refuse != nil {
		return f.refuse
	}
	f.calls = append(f.calls, call)
	f.completes = append(f.completes, complete)
	return nil
}

func (f *mockProtocol) after(_ time.Duration, task func()) func() {
	index := len(f.timers)
	f.timers = append(f.timers, task)
	return func() { f.timers[index] = nil }
}

func (f *mockProtocol) methods() []string {
	methods := []string{}
	for _, call := range f.calls {
		methods = append(methods, call.method)
	}
	return methods
}

func newMockQueue() (*inputQueue, *mockProtocol) {
	f := &mockProtocol{}
	return &inputQueue{send: f.send, after: f.after}, f
}

// The protocol may process calls out of order, so a call starts when the one before it completed.
// contract: platform.windows.input.queue-sends-one-call-at-a-time
func TestAQueueSendsOneCallAtATime(t *testing.T) {
	q, f := newMockQueue()
	var ended []string
	for _, method := range []string{"a", "b"} {
		if err := q.push(devToolsCall{method: method}, time.Second, func(err error) {
			if err != nil {
				t.Error(err)
			}
			ended = append(ended, method)
		}); err != nil {
			t.Fatal(err)
		}
	}
	if want := []string{focusEmulation.method}; !reflect.DeepEqual(f.methods(), want) {
		t.Fatalf("calls %v, want %v", f.methods(), want)
	}
	f.completes[0](nil)
	if want := []string{focusEmulation.method, "a"}; !reflect.DeepEqual(f.methods(), want) {
		t.Fatalf("calls %v, want %v", f.methods(), want)
	}
	f.completes[1](nil)
	if want := []string{"a"}; !reflect.DeepEqual(ended, want) {
		t.Fatalf("ended %v, want %v", ended, want)
	}
	f.completes[2](nil)
	if want := []string{"a", "b"}; !reflect.DeepEqual(ended, want) {
		t.Fatalf("ended %v, want %v", ended, want)
	}
}

// completingQueue is a queue whose calls a fake protocol completes at once.
func completingQueue() (*inputQueue, *mockProtocol) {
	q, f := newMockQueue()
	q.send = func(call devToolsCall, complete func(error)) error {
		if err := f.send(call, complete); err != nil {
			return err
		}
		complete(nil)
		return nil
	}
	return q, f
}

// contract: platform.windows.input.protocol-focus-is-the-virtual-key-window
func TestTheFocusEmulationOfOneWebViewIsTheVirtualKeyWindow(t *testing.T) {
	saved := platform.RecordNative
	var records [][2]string
	platform.RecordNative = func(_, event string, fields map[string]any) {
		if event == "native.input.virtual" {
			records = append(records, [2]string{fields["phase"].(string), fields["reason"].(string)})
		}
	}
	t.Cleanup(func() { platform.RecordNative, virtualKey = saved, nil })
	first, firstCalls := completingQueue()
	second, secondCalls := completingQueue()
	for _, step := range []struct {
		q      *inputQueue
		method string
	}{{first, "a"}, {first, "b"}, {second, "c"}} {
		if err := pushInput(step.q, devToolsCall{method: step.method}, time.Second, nil); err != nil {
			t.Fatal(err)
		}
	}
	if virtualKey != second {
		t.Fatal("the protocol input of the second web view did not make it the virtual key window")
	}
	emulate, end := focusEmulation.method, focusEnd.method
	if want := []string{emulate, "a", "b", end}; !reflect.DeepEqual(firstCalls.methods(), want) || first.focused {
		t.Fatalf("the first web view received %v and is focused %v, want %v", firstCalls.methods(), first.focused, want)
	}
	if !reflect.DeepEqual(firstCalls.calls[3], focusEnd) {
		t.Fatalf("the first web view ended with %v", firstCalls.calls[3])
	}
	if err := endVirtualKey("the check ended", time.Second); err != nil {
		t.Fatal(err)
	}
	if err := endVirtualKey("the check ended again", time.Second); err != nil || virtualKey != nil {
		t.Fatalf("a second end answered %v with the virtual key window %v", err, virtualKey)
	}
	if want := []string{emulate, "c", end}; !reflect.DeepEqual(secondCalls.methods(), want) {
		t.Fatalf("the second web view received %v, want %v", secondCalls.methods(), want)
	}
	if err := pushInput(first, devToolsCall{method: "d"}, time.Second, nil); err != nil || virtualKey != first {
		t.Fatalf("the next input of the ended web view answered %v with the virtual key window %v", err, virtualKey)
	}
	if want := []string{emulate, "a", "b", end, emulate, "d"}; !reflect.DeepEqual(firstCalls.methods(), want) {
		t.Fatalf("the first web view received %v, want %v", firstCalls.methods(), want)
	}
	forgetVirtualKey(second)
	if virtualKey != first {
		t.Fatal("the close of a web view that is not the virtual key window ended it")
	}
	forgetVirtualKey(first)
	entered, ended := "the DevTools protocol emulates the focus of the page", "ended"
	want := [][2]string{
		{"entered", entered},
		{ended, "another window became the virtual key window"},
		{"entered", entered},
		{ended, "the check ended"},
		{"entered", entered},
		{ended, "the virtual key window closed"},
	}
	if virtualKey != nil || !reflect.DeepEqual(records, want) {
		t.Fatalf("the virtual key window %v and the records %v, want the records %v", virtualKey, records, want)
	}
}

// A page shows :focus only while it counts as active, and a window behind others does not.
// contract: platform.windows.input.queue-emulates-focus-before-first-input-only
func TestAQueueEmulatesTheFocusBeforeItsFirstInputOnly(t *testing.T) {
	q, f := newMockQueue()
	if err := q.push(devToolsCall{method: "a"}, time.Second, nil); err != nil {
		t.Fatal(err)
	}
	if got := params(t, f.calls[0]); !reflect.DeepEqual(got, map[string]any{"enabled": true}) {
		t.Fatalf("params %v", got)
	}
	f.completes[0](nil)
	f.completes[1](nil)
	if err := q.push(devToolsCall{method: "b"}, time.Second, nil); err != nil {
		t.Fatal(err)
	}
	if want := []string{focusEmulation.method, "a", "b"}; !reflect.DeepEqual(f.methods(), want) {
		t.Fatalf("calls %v, want %v", f.methods(), want)
	}
}

// contract: platform.windows.input.failed-call-answers-its-failure
func TestACallThatFailsAnswersItsFailure(t *testing.T) {
	q, f := newMockQueue()
	failure := errors.New("the protocol refused")
	var got error
	if err := q.push(devToolsCall{method: "a"}, time.Second, func(err error) { got = err }); err != nil {
		t.Fatal(err)
	}
	f.completes[0](nil)
	f.completes[1](failure)
	if !errors.Is(got, failure) {
		t.Fatalf("got %v", got)
	}
}

// A key answers before its call ends, so the next input reports the failure of that call.
// contract: platform.windows.input.unanswered-failure-goes-to-next-input
func TestTheFailureOfACallWithNoAnswerGoesToTheNextInput(t *testing.T) {
	q, f := newMockQueue()
	failure := errors.New("the protocol refused")
	if err := q.push(devToolsCall{method: "a"}, time.Second, nil); err != nil {
		t.Fatal(err)
	}
	f.completes[0](nil)
	f.completes[1](failure)
	if err := q.push(devToolsCall{method: "b"}, time.Second, nil); !errors.Is(err, failure) {
		t.Fatalf("got %v", err)
	}
	if err := q.push(devToolsCall{method: "c"}, time.Second, nil); err != nil {
		t.Fatalf("the failure was reported once, then %v", err)
	}
}

// contract: platform.windows.input.call-that-cannot-start-answers-and-next-runs
func TestACallThatCannotStartAnswersItsFailureAndTheNextOneRuns(t *testing.T) {
	q, f := newMockQueue()
	q.focused = true
	failure := errors.New("no call")
	f.refuse = failure
	var got error
	if err := q.push(devToolsCall{method: "a"}, time.Second, func(err error) { got = err }); err != nil {
		t.Fatal(err)
	}
	if !errors.Is(got, failure) {
		t.Fatalf("got %v", got)
	}
	f.refuse = nil
	if err := q.push(devToolsCall{method: "b"}, time.Second, nil); err != nil {
		t.Fatal(err)
	}
	if want := []string{"b"}; !reflect.DeepEqual(f.methods(), want) {
		t.Fatalf("calls %v, want %v", f.methods(), want)
	}
}

// A call may never complete, so its wait ends, and a later input fails at once because the order of the calls is lost.
// contract: platform.windows.input.incomplete-call-ends-wait-and-stops-queue
func TestACallThatDoesNotCompleteEndsItsWaitAndStopsTheQueue(t *testing.T) {
	q, f := newMockQueue()
	q.focused = true
	var got []error
	if err := q.push(devToolsCall{method: "a"}, time.Second, func(err error) { got = append(got, err) }); err != nil {
		t.Fatal(err)
	}
	f.timers[0]()
	if len(got) != 1 || !errors.Is(got[0], errInputTimedOut) {
		t.Fatalf("got %v", got)
	}
	err := q.push(devToolsCall{method: "b"}, time.Second, nil)
	if err == nil || !strings.Contains(err.Error(), "did not complete") {
		t.Fatalf("the next input answered %v", err)
	}
	f.completes[0](nil)
	if len(got) != 1 {
		t.Fatalf("a late completion answered again: %v", got)
	}
	if err := q.push(devToolsCall{method: "c"}, time.Second, nil); err != nil {
		t.Fatalf("after the late completion %v", err)
	}
	if want := []string{"a", "c"}; !reflect.DeepEqual(f.methods(), want) {
		t.Fatalf("calls %v, want %v", f.methods(), want)
	}
}

// contract: platform.windows.input.completed-call-ends-its-wait
func TestACompletedCallEndsItsWait(t *testing.T) {
	q, f := newMockQueue()
	q.focused = true
	if err := q.push(devToolsCall{method: "a"}, time.Second, nil); err != nil {
		t.Fatal(err)
	}
	f.completes[0](nil)
	if f.timers[0] != nil {
		t.Fatal("the wait of a completed call goes on")
	}
}

// contract: platform.windows.input.call-answer-becomes-pointer-result
func TestAnAnswerOfACallBecomesThePointerResult(t *testing.T) {
	for _, test := range []struct {
		err  error
		want platform.PointerResult
	}{
		{nil, platform.PointerDelivered},
		{errInputTimedOut, platform.PointerUnreceived},
		{errors.New("refused"), platform.PointerRejected},
	} {
		if got := pointerResult(test.err); got != test.want {
			t.Fatalf("%v gives %v, want %v", test.err, got, test.want)
		}
	}
}

// A call whose parameters hold a number that JSON cannot carry, such as a pointer position of Infinity, writes no parameters and
// does not panic, so the input fails with its refusal and the host goes on (docs/spec/hosts.md#rules, F2066).
// contract: host.json-write.refuses-a-number-json-cannot-carry
func TestCallRefusesParametersThatJSONCannotCarry(t *testing.T) {
	var call devToolsCall
	panicked := func() (value any) {
		defer func() { value = recover() }()
		call = newCall("Input.dispatchMouseEvent", map[string]any{"type": "mouseMoved", "x": math.Inf(1), "y": 2.0})
		return nil
	}()
	if panicked != nil {
		t.Fatalf("newCall panicked: %v", panicked)
	}
	want := "Input.dispatchMouseEvent: x is Infinity, which JSON cannot carry"
	if call.method != "Input.dispatchMouseEvent" || call.params != "" || call.refusal == nil || call.refusal.Error() != want {
		t.Fatalf("newCall gives %+v, want the method without parameters and the refusal %s", call, want)
	}
}
