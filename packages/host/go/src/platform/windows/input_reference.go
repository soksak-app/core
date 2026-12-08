//go:build windows && diagnostics

package windows

// The diagnostic input reference of Windows is an ordinary multiline edit control of the system, a child window of the window above
// its web view, which compares the native keyboard input of a person with the keys that the document receives
// (docs/spec/endpoint.md). The edit control takes the keys of its thread and the composition of the input method through IMM32, which
// shows the composition outside the text of the control, so the document of the reference is its text with the composition string at
// the caret. A wait is answered from a subclass of the control, which checks the state after the control handled each message, so it
// follows the keys, the compositions and the text changes without polling.

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"runtime"
	"strings"
	"sync"
	"syscall"
	"unicode/utf16"
	"unicode/utf8"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var (
	procGetWindowTextW           = user32.NewProc("GetWindowTextW")
	procGetWindowTextLengthW     = user32.NewProc("GetWindowTextLengthW")
	procDestroyReference         = user32.NewProc("DestroyWindow")
	procSendReferenceMessage     = user32.NewProc("SendMessageW")
	procImmGetContext            = imm32.NewProc("ImmGetContext")
	procImmReleaseContext        = imm32.NewProc("ImmReleaseContext")
	procImmGetCompositionStringW = imm32.NewProc("ImmGetCompositionStringW")
)

const (
	referenceStyle    = 0x40000000 | 0x10000000 | 0x00800000 | 0x00200000 | 0x0004 | 0x0040 | 0x1000 // WS_CHILD, WS_VISIBLE, WS_BORDER, WS_VSCROLL, ES_MULTILINE, ES_AUTOVSCROLL, ES_WANTRETURN
	referenceSubclass = 0x5EF                                                                        // the identifier of the subclass of an input reference
	emGetSel          = 0x00B0                                                                       // EM_GETSEL
	gcsCompStr        = 0x0008                                                                       // GCS_COMPSTR
	gcsCursorPos      = 0x0080                                                                       // GCS_CURSORPOS
	referenceInset    = 20.0
	referenceWidth    = 360.0
	referenceHeight   = 160.0
)

// referenceState is the open input reference of a window and its pending wait.
type referenceState struct {
	window, edit uintptr
	// done answers the pending wait, and expected is its document; unmarked tells that the wait also requires no composition.
	done     func(json.RawMessage, error)
	expected string
	unmarked bool
}

// inputReferences are the open input references by window. Only the UI thread reads and changes them.
var inputReferences = map[uintptr]*referenceState{}

// referenceRange is a range in UTF-16 code units.
type referenceRange struct {
	Location int `json:"location"`
	Length   int `json:"length"`
}

// referenceFrame is the place of the control in the client area of its window in points.
type referenceFrame struct {
	X float64 `json:"x"`
	Y float64 `json:"y"`
	W float64 `json:"w"`
	H float64 `json:"h"`
}

// referenceReply is the state that open, read and focus answer.
type referenceReply struct {
	Open                bool            `json:"open"`
	Document            string          `json:"document"`
	Selected            referenceRange  `json:"selected"`
	Marked              *referenceRange `json:"marked"`
	Focused             bool            `json:"focused"`
	InputContextCurrent bool            `json:"inputContextCurrent"`
	Frame               referenceFrame  `json:"frame"`
}

// referenceDocument is the document of the reference: the text with the composition at the caret, the selection, which is the
// cursor of the composition while one stands, and the range of the composition, or nil.
func referenceDocument(text []uint16, selectionStart, selectionEnd int, composition []uint16, cursor int) (string, referenceRange, *referenceRange) {
	if len(composition) == 0 {
		return string(utf16.Decode(text)), referenceRange{selectionStart, selectionEnd - selectionStart}, nil
	}
	document := append(append(append([]uint16{}, text[:selectionStart]...), composition...), text[selectionEnd:]...)
	return string(utf16.Decode(document)), referenceRange{selectionStart + cursor, 0}, &referenceRange{selectionStart, len(composition)}
}

// referencePlace is the frame of the control in a client area of width by height points: inset 20 points from its top left, at most
// 360 by 160 points and 20 points from its right and bottom edges. A client area smaller than 80 by 80 points has no place.
func referencePlace(width, height float64) (referenceFrame, error) {
	if width < 80 || height < 80 {
		return referenceFrame{}, errors.New("input reference requires a content area of at least 80 by 80 points")
	}
	return referenceFrame{referenceInset, referenceInset, math.Min(referenceWidth, width-2*referenceInset),
		math.Min(referenceHeight, height-2*referenceInset)}, nil
}

// text reads the text of the control.
func (r *referenceState) text() []uint16 {
	// default: GetWindowTextLengthW answers 0 for an empty control, and a failure leaves the empty text that the read then gives.
	length, _, _ := procGetWindowTextLengthW.Call(r.edit)
	buffer := make([]uint16, length+1)
	// default: GetWindowTextW answers the number of the units that it copied, which ends the text.
	copied, _, _ := procGetWindowTextW.Call(r.edit, uintptr(unsafe.Pointer(&buffer[0])), uintptr(len(buffer)))
	return buffer[:copied]
}

// composition reads the composition string of the input context of the control and the cursor in it, empty without one.
func (r *referenceState) composition() ([]uint16, int) {
	// default: a control without an input context, as on a system without an input method, has no composition.
	context, _, _ := procImmGetContext.Call(r.edit)
	if context == 0 {
		return nil, 0
	}
	defer func() {
		// silent: ImmReleaseContext reports its failure in its result alone and sets no last error.
		if released, _, _ := procImmReleaseContext.Call(r.edit, context); released == 0 {
			logError("input reference", fmt.Sprintf("the input context of the edit control %#x was not released", r.edit))
		}
	}()
	// default: ImmGetCompositionStringW answers the bytes of the string, 0 without a composition and a negative error code, which
	// reads as none.
	size, _, _ := procImmGetCompositionStringW.Call(context, gcsCompStr, 0, 0)
	if int32(size) <= 0 {
		return nil, 0
	}
	units := make([]uint16, int32(size)/2)
	// default: as for the size.
	procImmGetCompositionStringW.Call(context, gcsCompStr, uintptr(unsafe.Pointer(&units[0])), size)
	// default: GCS_CURSORPOS answers the cursor in units of the string.
	cursor, _, _ := procImmGetCompositionStringW.Call(context, gcsCursorPos, 0, 0)
	return units, min(max(int(int32(cursor)), 0), len(units))
}

// state is the reply of the reference.
func (r *referenceState) state() (json.RawMessage, error) {
	var start, end uint32
	// default: EM_GETSEL writes the selection into the two values and answers them packed as well.
	procSendReferenceMessage.Call(r.edit, emGetSel, uintptr(unsafe.Pointer(&start)), uintptr(unsafe.Pointer(&end)))
	text := r.text()
	selectionStart, selectionEnd := min(int(start), len(text)), min(int(end), len(text))
	composition, cursor := r.composition()
	document, selected, marked := referenceDocument(text, selectionStart, selectionEnd, composition, cursor)
	width, height, err := contentSize(r.window)
	if err != nil {
		return nil, err
	}
	frame, err := referencePlace(width, height)
	if err != nil {
		return nil, err
	}
	// default: GetFocus and GetForegroundWindow set no error that GetLastError reads, so their values are the whole answer.
	focus, _, _ := procGetFocus.Call()
	// default: as for GetFocus.
	foreground, _, _ := procGetForegroundWindow.Call()
	reply := referenceReply{Open: true, Document: document, Selected: selected, Marked: marked, Focused: focus == r.edit,
		InputContextCurrent: focus == r.edit && foreground == r.window, Frame: frame}
	return json.Marshal(reply)
}

// finish answers the pending wait of r with its state, or with failure.
func (r *referenceState) finish(failure error) {
	done := r.done
	if done == nil {
		return
	}
	r.done, r.expected = nil, ""
	if failure != nil {
		done(nil, failure)
		return
	}
	done(r.state())
}

// check answers the pending wait of r once the document equals its document, and for wait once no composition stands.
func (r *referenceState) check() {
	if r.done == nil {
		return
	}
	// default: the wait judges only whether a composition stands, not its cursor.
	composition, _ := r.composition()
	if r.unmarked && len(composition) > 0 {
		return
	}
	state, err := r.state()
	if err != nil {
		r.finish(err)
		return
	}
	var read referenceReply
	if err := json.Unmarshal(state, &read); err != nil {
		r.finish(err)
		return
	}
	if read.Document == r.expected {
		r.finish(nil)
	}
}

// referenceProcedure is the subclass procedure of an input reference: it checks the pending wait after the control handled each
// message, and the destruction of the control, with its window or by close, ends the reference.
var referenceProcedure = sync.OnceValue(func() uintptr {
	var procedure uintptr
	procedure = syscall.NewCallback(func(edit, message, wParam, lParam, _, window uintptr) uintptr {
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(edit, message, wParam, lParam)
		reference := inputReferences[window]
		if reference == nil || reference.edit != edit {
			return result
		}
		if message == wmDestroy {
			delete(inputReferences, window)
			reference.finish(errors.New("input reference closed before the expected document"))
			// WM_DESTROY comes before WM_NCDESTROY, at which the system removes the subclasses that remain, so the subclass is
			// still there and a failed removal is a failure.
			// silent: RemoveWindowSubclass reports its failure in its result alone and sets no last error.
			if removed, _, _ := procRemoveWindowSubclass.Call(edit, procedure, referenceSubclass); removed == 0 {
				logError("input reference", fmt.Sprintf("the subclass of the edit control %#x was not removed", edit))
			}
			return result
		}
		reference.check()
		return result
	})
	return procedure
})

// openReference creates the control in window, above the views of the window, without the focus.
func openReference(window uintptr) (*referenceState, error) {
	width, height, err := contentSize(window)
	if err != nil {
		return nil, err
	}
	frame, err := referencePlace(width, height)
	if err != nil {
		return nil, err
	}
	scale, err := windowScale(window)
	if err != nil {
		return nil, err
	}
	pixels := func(points float64) uintptr { return uintptr(int32(math.Round(points * scale))) }
	// default: the class name EDIT holds no NUL, so its conversion does not fail.
	class, _ := syscall.UTF16PtrFromString("EDIT")
	// default: GetModuleHandleW of the executable does not fail.
	instance, _, _ := procGetModuleHandleW.Call(0)
	edit, _, err := procCreateWindowExW.Call(0, uintptr(unsafe.Pointer(class)), 0, referenceStyle, pixels(frame.X), pixels(frame.Y),
		pixels(frame.W), pixels(frame.H), window, 0, instance, 0)
	if edit == 0 {
		return nil, fmt.Errorf("input reference: CreateWindowExW of the edit control: %w", err)
	}
	// The control stands above the web view and the other child windows, which take the input of a point before the windows below, and
	// directly below the window buttons of a window that has them.
	if placed, _, err := procSetWindowPos.Call(edit, topPlace(window), 0, 0, 0, 0, swpNoSize|swpNoMove|swpNoActivate); placed == 0 {
		return nil, errors.Join(fmt.Errorf("input reference: the order of the edit control: %w", err), destroyReference(edit))
	}
	// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
	if done, _, _ := procSetWindowSubclass.Call(edit, referenceProcedure(), referenceSubclass, window); done == 0 {
		return nil, errors.Join(errors.New("input reference: the edit control was not subclassed"), destroyReference(edit))
	}
	reference := &referenceState{window: window, edit: edit}
	inputReferences[window] = reference
	return reference, nil
}

// InputReference opens, reads, focuses, waits for or closes the input reference of window and answers done once. Call it on the UI
// thread.
func (implementation) InputReference(window platform.Window, action string, document *string, done func(json.RawMessage, error)) {
	// The edit control holds its text as a NUL-terminated string, so a document with a NUL is a text that no control holds, and the
	// wait for it would never end.
	if strings.ContainsRune(action, 0) || document != nil && strings.ContainsRune(*document, 0) {
		done(nil, errors.New("input reference action and document cannot contain NUL"))
		return
	}
	known := map[string]bool{"open": true, "read": true, "focus": true, "wait-document": true, "wait": true, "close": true}
	if !known[action] {
		done(nil, errors.New("input reference action must be open, read, focus, wait-document, wait or close"))
		return
	}
	waits := action == "wait" || action == "wait-document"
	if waits != (document != nil) || document != nil && !utf8.ValidString(*document) {
		done(nil, errors.New("input reference document is required only for wait-document and wait and must be valid UTF-8"))
		return
	}
	handle := uintptr(window)
	reference := inputReferences[handle]
	closed := json.RawMessage(`{"open":false}`)
	switch action {
	case "close":
		if reference != nil {
			delete(inputReferences, handle)
			reference.finish(errors.New("input reference closed before the expected document"))
			// The destruction of the control ends its subclass.
			if err := destroyReference(reference.edit); err != nil {
				done(nil, err)
				return
			}
		}
		done(closed, nil)
		return
	case "open":
		if reference == nil {
			opened, err := openReference(handle)
			if err != nil {
				done(nil, err)
				return
			}
			reference = opened
		}
	case "focus":
		if reference == nil {
			done(nil, errors.New("input reference is closed"))
			return
		}
		if err := focusReference(reference.edit); err != nil {
			done(nil, err)
			return
		}
	}
	if !waits {
		if reference == nil {
			done(closed, nil)
			return
		}
		done(reference.state())
		return
	}
	if reference == nil {
		done(nil, errors.New("input reference is closed"))
		return
	}
	if reference.done != nil {
		done(nil, errors.New("input reference already has a pending wait"))
		return
	}
	reference.done, reference.expected, reference.unmarked = done, *document, action == "wait"
	reference.check()
}

// EndInputReferenceWait ends the pending wait of the reference of window, naming reason and the state in its failure. Call it on the
// UI thread.
func (implementation) EndInputReferenceWait(window platform.Window, reason string) {
	reference := inputReferences[uintptr(window)]
	if reference == nil || reference.done == nil {
		return
	}
	state, err := reference.state()
	if err != nil {
		state = json.RawMessage(err.Error())
	}
	reference.finish(fmt.Errorf("input reference did not reach the expected document before %s: %s", reason, state))
}

// destroyReference destroys the edit control of a reference, nil when DestroyWindow destroyed it.
func destroyReference(edit uintptr) error {
	if destroyed, _, err := procDestroyReference.Call(edit); destroyed == 0 {
		return fmt.Errorf("input reference: the edit control was not destroyed: %w", err)
	}
	return nil
}

// focusReference gives the focus to the edit control of a reference. SetFocus answers the window that had the focus, or 0 with the
// last error, which it sets only when it fails, so the last error is cleared before the call, on the thread of the call; the read
// of the focus after it is the outcome.
func focusReference(edit uintptr) error {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	// SetLastError returns no value.
	procSetLastError.Call(0)
	previous, _, err := procSetFocus.Call(edit)
	// default: GetFocus sets no error that GetLastError reads, so its value is the whole answer.
	focus, _, _ := procGetFocus.Call()
	if focus == edit {
		return nil
	}
	answered := fmt.Sprintf("the window %#x that had the focus", previous)
	if previous == 0 && err == sys.ERROR_SUCCESS {
		answered = "no window that had the focus"
	} else if previous == 0 {
		answered = err.Error()
	}
	return fmt.Errorf("input reference refused the focus: the focus is %#x, and SetFocus answered %s", focus, answered)
}
