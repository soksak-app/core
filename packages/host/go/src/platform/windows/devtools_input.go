package windows

import (
	"encoding/json"
	"errors"
	"fmt"
	"time"
	"unicode"
	"unicode/utf16"
	"unicode/utf8"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The pointer phases of platform.Platform.InjectPointer.
const (
	phaseMove = iota
	phasePress
	phaseDrag
	phaseRelease
	phaseScroll
)

// maxClicks is the largest click count of a press and a release, as on the other platforms.
const maxClicks = 3

// devToolsCall is one call of the DevTools protocol, with its parameters as JSON.
type devToolsCall struct {
	method, params string
}

// newCall builds the call of method. The parameters are maps of plain values, so they always encode.
func newCall(method string, params map[string]any) devToolsCall {
	text, err := json.Marshal(params)
	if err != nil {
		panic(err)
	}
	return devToolsCall{method, string(text)}
}

// pressState is the open press of each button of a window and the pointer that holds them. A page has one mouse pointer, so a
// window holds one press of each button, all of one pointer.
type pressState struct {
	open [2]bool
	// holder is the pointer of the open presses; it is empty while no press is open.
	holder string
	// at is the point of the last delivered down or drag of each open press, in CSS pixels of the web view.
	at [2][2]float64
	// interrupted holds the message of each press that the input of a person ended, which the next drag or up of its pointer and
	// button answers once, and which a delivered down of them forgets.
	interrupted map[pressKey]string
}

// pressKey is the pointer and the button of a press.
type pressKey struct {
	pointer string
	button  int
}

// interruption answers a drag or a release of a press that the input of a person ended with the message of the interruption, once.
func (s *pressState) interruption(pointer string, phase, button int) (string, bool) {
	if phase != phaseDrag && phase != phaseRelease {
		return "", false
	}
	key := pressKey{pointer, button}
	message, ok := s.interrupted[key]
	delete(s.interrupted, key)
	return message, ok
}

// endedPress is a press that the input of a person ended: the release that its web view receives and the message of the interruption.
type endedPress struct {
	pointer string
	button  int
	release devToolsCall
	message string
}

// interrupt ends every open press. describe gives the message of the interruption of the press of pointer whose last down or drag
// was at the point at. Each press is released with no button at that point, as a release of a person after the end of the
// gesture, and the next drag or up of its pointer and button answers the message.
func (s *pressState) interrupt(describe func(pointer string, at [2]float64) string) []endedPress {
	var ended []endedPress
	pointer := s.holder
	for button := range s.open {
		if !s.open[button] {
			continue
		}
		s.open[button] = false
		at := s.at[button]
		message := describe(pointer, at)
		if s.interrupted == nil {
			s.interrupted = map[pressKey]string{}
		}
		s.interrupted[pressKey{pointer, button}] = message
		release := newCall("Input.dispatchMouseEvent", map[string]any{"type": "mouseReleased", "x": at[0], "y": at[1], "button": "none",
			"buttons": s.buttons(-1, false), "clickCount": 0})
		ended = append(ended, endedPress{pointer, button, release, message})
	}
	if s.open == [2]bool{} {
		s.holder = ""
	}
	return ended
}

// pointerHeldReason is the reason of a PointerHeld rejection: the page has one mouse pointer, which the presses of holder take.
const pointerHeldReason = "the page has one mouse pointer"

// buttons is the protocol's mask of the open presses, with button changed to pressed.
func (s *pressState) buttons(button int, pressed bool) int {
	open := s.open
	if button >= 0 && button < len(open) {
		open[button] = pressed
	}
	mask := 0
	if open[0] {
		mask |= 1
	}
	if open[1] {
		mask |= 2
	}
	return mask
}

// call returns the call that delivers a pointer input of pointer, or the result of an input that is not sent. x and y are CSS pixels of
// the web view at the content area of the window. It keeps the press rules of the other platforms: a button has one press, and a drag and
// a release need it. While another pointer holds a press, a move, a press, a drag and a release are PointerHeld, and a scroll is sent.
func (s *pressState) call(pointer string, x, y float64, phase, button int, deltaX, deltaY float64, clicks int) (devToolsCall, platform.PointerResult) {
	if button != 0 && button != 1 {
		return devToolsCall{}, platform.PointerRejected
	}
	if s.holder != "" && s.holder != pointer && phase != phaseScroll {
		return devToolsCall{}, platform.PointerHeld
	}
	name := "left"
	if button == 1 {
		name = "right"
	}
	event := map[string]any{"x": x, "y": y, "button": "none", "clickCount": 0}
	switch phase {
	case phaseMove:
		event["type"] = "mouseMoved"
		event["buttons"] = s.buttons(-1, false)
	case phaseScroll:
		event["type"], event["deltaX"], event["deltaY"] = "mouseWheel", deltaX, deltaY
		event["buttons"] = s.buttons(-1, false)
	case phasePress:
		if s.open[button] {
			return devToolsCall{}, platform.PointerPressOpen
		}
		if clicks < 1 || clicks > maxClicks {
			return devToolsCall{}, platform.PointerRejected
		}
		event["type"], event["button"], event["clickCount"] = "mousePressed", name, clicks
		event["buttons"] = s.buttons(button, true)
	case phaseDrag:
		if !s.open[button] {
			return devToolsCall{}, platform.PointerRejected
		}
		event["type"], event["button"] = "mouseMoved", name
		event["buttons"] = s.buttons(-1, false)
	case phaseRelease:
		if !s.open[button] || clicks < 1 || clicks > maxClicks {
			return devToolsCall{}, platform.PointerRejected
		}
		event["type"], event["button"], event["clickCount"] = "mouseReleased", name, clicks
		event["buttons"] = s.buttons(button, false)
	default:
		return devToolsCall{}, platform.PointerRejected
	}
	return newCall("Input.dispatchMouseEvent", event), platform.PointerDelivered
}

// delivered records a pointer input of pointer at x, y that reached the page. An input that failed leaves the press as it was.
func (s *pressState) delivered(pointer string, phase, button int, x, y float64) {
	switch phase {
	case phasePress:
		s.open[button] = true
		s.holder = pointer
		s.at[button] = [2]float64{x, y}
		delete(s.interrupted, pressKey{pointer, button})
	case phaseDrag:
		s.at[button] = [2]float64{x, y}
	case phaseRelease:
		s.open[button] = false
		if s.open == [2]bool{} {
			s.holder = ""
		}
	}
}

// namedKey is a key that the name of input.key gives.
type namedKey struct {
	key, code string
	virtual   int
	text      string
}

// namedKeys holds the key names of input.key (docs/spec/exposure.md).
var namedKeys = map[string]namedKey{
	"Enter":      {"Enter", "Enter", 0x0D, "\r"},
	"Tab":        {"Tab", "Tab", 0x09, "\t"},
	"Escape":     {"Escape", "Escape", 0x1B, ""},
	"Backspace":  {"Backspace", "Backspace", 0x08, ""},
	"Delete":     {"Delete", "Delete", 0x2E, ""},
	"Space":      {" ", "Space", 0x20, " "},
	"ArrowLeft":  {"ArrowLeft", "ArrowLeft", 0x25, ""},
	"ArrowUp":    {"ArrowUp", "ArrowUp", 0x26, ""},
	"ArrowRight": {"ArrowRight", "ArrowRight", 0x27, ""},
	"ArrowDown":  {"ArrowDown", "ArrowDown", 0x28, ""},
	"Home":       {"Home", "Home", 0x24, ""},
	"End":        {"End", "End", 0x23, ""},
	"PageUp":     {"PageUp", "PageUp", 0x21, ""},
	"PageDown":   {"PageDown", "PageDown", 0x22, ""},
}

// characterKey returns the key of one character. A letter and a digit have a physical key, and any other character has only its text.
func characterKey(character string) (namedKey, bool) {
	r, size := utf8.DecodeRuneInString(character)
	if character == "" || r == utf8.RuneError || size != len(character) {
		return namedKey{}, false
	}
	found := namedKey{key: character, text: character}
	switch upper := unicode.ToUpper(r); {
	case upper >= 'A' && upper <= 'Z':
		found.code, found.virtual = "Key"+string(upper), int(upper)
	case r >= '0' && r <= '9':
		found.code, found.virtual = "Digit"+string(r), int(r)
	}
	return found, true
}

// The modifiers of input.key.
const (
	modifierShift = 1 << iota
	modifierControl
	modifierOption
	modifierCommand
)

// protocolModifiers is the protocol's bit sum of the modifiers of input.key: Alt 1, Ctrl 2, Meta 4, Shift 8.
func protocolModifiers(modifiers uint) int {
	bits := 0
	if modifiers&modifierOption != 0 {
		bits |= 1
	}
	if modifiers&modifierControl != 0 {
		bits |= 2
	}
	if modifiers&modifierCommand != 0 {
		bits |= 4
	}
	if modifiers&modifierShift != 0 {
		bits |= 8
	}
	return bits
}

// keyCall returns the call that delivers a key input. A key types the given text, and without one its own characters unless Control,
// Option or Command holds it. A key that types nothing goes down as rawKeyDown, which inserts nothing.
func keyCall(name, text string, modifiers uint, down bool) (devToolsCall, platform.PointerResult) {
	found, ok := namedKeys[name]
	if !ok {
		if found, ok = characterKey(name); !ok {
			return devToolsCall{}, platform.PointerRejected
		}
	}
	event := map[string]any{"key": found.key, "modifiers": protocolModifiers(modifiers)}
	if found.code != "" {
		event["code"], event["windowsVirtualKeyCode"] = found.code, found.virtual
	}
	if !down {
		event["type"] = "keyUp"
		return newCall("Input.dispatchKeyEvent", event), platform.PointerDelivered
	}
	types := text
	if types == "" && modifiers&(modifierControl|modifierOption|modifierCommand) == 0 {
		types = found.text
	}
	event["type"] = "rawKeyDown"
	if types != "" {
		event["type"], event["text"], event["unmodifiedText"] = "keyDown", types, types
	}
	return newCall("Input.dispatchKeyEvent", event), platform.PointerDelivered
}

// The phases of platform.Platform.InjectText.
const (
	textMark = iota
	textInsert
	textUnmark
)

// textCalls returns the calls that give one step of a composition to the focused element of the page, and the marked text after
// it. marked is the marked text before the step, which the page holds after an earlier mark. A mark sets the composition with
// Input.imeSetComposition; an insert commits text with Input.insertText, which replaces the composition, after a composition of
// text over its replacement range when it has one; an unmark commits the marked text as it is, and does nothing without one. A
// selection outside the text, a range with a negative length and an unknown phase are refused. Ranges count UTF-16 code units.
func textCalls(phase int, text string, selectionStart, selectionLength, replacementStart, replacementLength int, marked string) ([]devToolsCall, string, platform.PointerResult) {
	length := len(utf16.Encode([]rune(text)))
	composition := func(start, end int) devToolsCall {
		params := map[string]any{"text": text, "selectionStart": start, "selectionEnd": end}
		if replacementStart >= 0 {
			params["replacementStart"], params["replacementEnd"] = replacementStart, replacementStart+replacementLength
		}
		return newCall("Input.imeSetComposition", params)
	}
	if replacementStart >= 0 && replacementLength < 0 {
		return nil, marked, platform.PointerRejected
	}
	switch phase {
	case textMark:
		if selectionStart < 0 || selectionLength < 0 || selectionStart+selectionLength > length {
			return nil, marked, platform.PointerRejected
		}
		return []devToolsCall{composition(selectionStart, selectionStart+selectionLength)}, text, platform.PointerDelivered
	case textInsert:
		insert := newCall("Input.insertText", map[string]any{"text": text})
		if replacementStart < 0 {
			return []devToolsCall{insert}, "", platform.PointerDelivered
		}
		return []devToolsCall{composition(length, length), insert}, "", platform.PointerDelivered
	case textUnmark:
		if marked == "" {
			return nil, "", platform.PointerDelivered
		}
		return []devToolsCall{newCall("Input.insertText", map[string]any{"text": marked})}, "", platform.PointerDelivered
	}
	return nil, marked, platform.PointerRejected
}

// focusEmulation makes a page count as active. Its :focus needs that, and a window behind others is not active.
var focusEmulation = newCall("Emulation.setFocusEmulationEnabled", map[string]any{"enabled": true})

// errInputTimedOut is the answer of a call that did not complete within its wait.
var errInputTimedOut = errors.New("the web view did not complete the input")

// queuedCall is a call of an inputQueue with its answer, which is nil for an input that answered when it was queued.
type queuedCall struct {
	call     devToolsCall
	wait     time.Duration
	answer   func(error)
	answered bool
}

// inputQueue sends the calls of one web view. The protocol may process calls out of order, so a call starts when the one before it
// completed. Use it on the UI thread: send completes there, and after runs its task there.
type inputQueue struct {
	// send starts a call, and complete runs when it ends. An error means that complete does not run.
	send func(call devToolsCall, complete func(error)) error
	// after runs task after a wait, unless the returned function cancels it.
	after func(wait time.Duration, task func()) (cancel func())

	waiting []*queuedCall
	current *queuedCall
	// failed is the failure of a call that has no answer, which the next input reports.
	failed error
	// focused is whether the focus emulation was asked for.
	focused bool
}

// push queues a call, and answer receives its end. The returned error is why the input was not queued: the failure of an earlier call
// with no answer, or a call that has not completed, after which the order of the calls is not known.
func (q *inputQueue) push(call devToolsCall, wait time.Duration, answer func(error)) error {
	if failed := q.failed; failed != nil {
		q.failed = nil
		return failed
	}
	if q.current != nil && q.current.answered {
		return fmt.Errorf("the input call %s before this one did not complete", q.current.call.method)
	}
	if !q.focused {
		q.focused = true
		q.waiting = append(q.waiting, &queuedCall{call: focusEmulation, wait: wait})
	}
	q.waiting = append(q.waiting, &queuedCall{call: call, wait: wait, answer: answer})
	q.next()
	return nil
}

// endFocus queues the end of the focus emulation, so the page counts as active only while its window is, and the next input asks for
// the emulation again. The call is queued while the queue counts the emulation as asked for, so no call that asks for it comes first.
func (q *inputQueue) endFocus(wait time.Duration) error {
	err := q.push(focusEnd, wait, nil)
	q.focused = false
	return err
}

// focusEnd makes a page count as active only while its window is.
var focusEnd = newCall("Emulation.setFocusEmulationEnabled", map[string]any{"enabled": false})

// The virtual key window of Windows is the window whose web views the DevTools protocol makes count as active: the first protocol input
// of a web view enables Emulation.setFocusEmulationEnabled, so its page answers as focused while the window is behind others, as the
// virtual key window of macOS answers as the key window. A process has at most one: the protocol input of a web view of another window
// moves it there, the close of the main web view of its window ends it, and VirtualKeyEnd ends it with the reason of its ender. The
// input of a native web view of the window keeps it and adds the emulation of that web view, which its end ends too
// (docs/spec/native-surfaces.md#native-web-views-on-windows). Each change of the window is recorded as native.input.virtual, and an
// ended web view enables the emulation again at its next protocol input (docs/spec/exposure.md).

// virtualKey is the input queue of the main web view of the window whose pages count as focused through the protocol, or nil, and
// virtualMembers the queues of the other web views of that window whose focus emulation is on. Only the UI thread reads and changes them.
var (
	virtualKey     *inputQueue
	virtualMembers []*inputQueue
)

// recordVirtual stores the change of the virtual key window.
func recordVirtual(phase, reason string) {
	platform.RecordNative("info", "native.input.virtual", map[string]any{"phase": phase, "reason": reason})
}

// pushInput queues a protocol call on q, the queue of the main web view of a window (pushInputOf).
func pushInput(q *inputQueue, call devToolsCall, wait time.Duration, answer func(error)) error {
	return pushInputOf(q, q, call, wait, answer)
}

// pushInputOf queues a protocol call on q, the queue of a web view of the window whose main web view has the queue key; the call that
// enables the focus emulation of its page makes that window the virtual key window.
func pushInputOf(key, q *inputQueue, call devToolsCall, wait time.Duration, answer func(error)) error {
	entering := !q.focused
	if err := q.push(call, wait, answer); err != nil {
		return err
	}
	if !entering {
		return nil
	}
	if virtualKey != key {
		if virtualKey != nil {
			if err := endVirtualKey("another window became the virtual key window", wait); err != nil {
				return err
			}
		}
		virtualKey = key
		recordVirtual("entered", "the DevTools protocol emulates the focus of the page")
	}
	if q != key {
		virtualMembers = append(virtualMembers, q)
	}
	return nil
}

// endVirtualKey ends the virtual key window with reason: each of its web views whose emulation is on stops the focus emulation, so its
// page answers as focused only while its window is the foreground window. Without a virtual key window it does nothing.
func endVirtualKey(reason string, wait time.Duration) error {
	q := virtualKey
	if q == nil {
		return nil
	}
	members := virtualMembers
	virtualKey, virtualMembers = nil, nil
	recordVirtual("ended", reason)
	var err error
	for _, queue := range append([]*inputQueue{q}, members...) {
		if queue.focused {
			err = errors.Join(err, queue.endFocus(wait))
		}
	}
	return err
}

// forgetVirtualKey forgets the web view of q, which closed, without a call: the close of the main web view of the virtual key window
// ends it, and the close of another web view of it removes that web view.
func forgetVirtualKey(q *inputQueue) {
	if q == nil {
		return
	}
	if q == virtualKey {
		virtualKey, virtualMembers = nil, nil
		recordVirtual("ended", "the virtual key window closed")
		return
	}
	for index, member := range virtualMembers {
		if member == q {
			virtualMembers = append(virtualMembers[:index:index], virtualMembers[index+1:]...)
			return
		}
	}
}

// next starts the first waiting call, unless a call has not completed.
func (q *inputQueue) next() {
	for q.current == nil && len(q.waiting) > 0 {
		entry := q.waiting[0]
		q.waiting = q.waiting[1:]
		q.current = entry
		// timer bound DevTools call completion: a call that the web view never completes gives no event, so the next input reports it
		// after the wait of the call.
		cancel := q.after(entry.wait, func() { q.timedOut(entry) })
		err := q.send(entry.call, func(err error) {
			cancel()
			q.completed(entry, err)
		})
		if err != nil {
			cancel()
			q.completed(entry, err)
		}
	}
}

// timedOut ends the wait of a call. Later calls wait for its completion, because they must not pass it.
func (q *inputQueue) timedOut(entry *queuedCall) {
	entry.answered = true
	if entry.answer != nil {
		entry.answer(errInputTimedOut)
	}
}

// completed ends a call and starts the next one. A call that timed out has answered.
func (q *inputQueue) completed(entry *queuedCall, err error) {
	q.current = nil
	switch {
	case entry.answered:
	case entry.answer != nil:
		entry.answered = true
		entry.answer(err)
	case err != nil:
		q.failed = fmt.Errorf("%s: %w", entry.call.method, err)
	}
	q.next()
}

// pointerResult is the result of a pointer input from the answer of its call.
func pointerResult(err error) platform.PointerResult {
	switch {
	case err == nil:
		return platform.PointerDelivered
	case errors.Is(err, errInputTimedOut):
		return platform.PointerUnreceived
	}
	return platform.PointerRejected
}
