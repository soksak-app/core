//go:build windows

package windows

// The keys of input.key in the foreground window of the application go through SendInput, the input of the system, as the keyboard
// of a person sends them: a key with a physical key is its scan code, which the keyboard layout and the input method of the focus
// translate, and a text that no physical key types is its UTF-16 units as KEYEVENTF_UNICODE, which the system delivers as VK_PACKET
// characters. The system delivers both to the focus of the foreground window, so a key of another window of an active application is
// refused, as on macOS, and a window of an application that is not active takes its keys through the DevTools protocol (input.go).

import (
	"fmt"
	"strings"
	"unicode/utf16"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var procSendInput = user32.NewProc("SendInput")

const (
	inputKeyboard = 1 // INPUT_KEYBOARD

	keyExtended = 0x0001 // KEYEVENTF_EXTENDEDKEY
	keyUp       = 0x0002 // KEYEVENTF_KEYUP
	keyUnicode  = 0x0004 // KEYEVENTF_UNICODE
	keyScanCode = 0x0008 // KEYEVENTF_SCANCODE
)

// notKeyWindowReason is the reason of a key to a window while another window of the application is the foreground window.
const notKeyWindowReason = "another window is the key window"

// keyEvent is one keyboard input: the scan code of a physical key with its flags, or one UTF-16 unit of a text with KEYEVENTF_UNICODE.
type keyEvent struct {
	scan  uint16
	flags uint32
}

// systemKeyInput is INPUT with KEYBDINPUT in its union, which the alignment of its dwExtraInfo places at offset 8; the union is as
// large as MOUSEINPUT.
type systemKeyInput struct {
	kind    uint32
	_       uint32
	virtual uint16
	scan    uint16
	flags   uint32
	time    uint32
	extra   uintptr
	_       [8]byte
}

// physicalKey is the scan code of set 1 of a key of the keyboard, and whether it has the E0 prefix of the extended keys.
type physicalKey struct {
	scan     uint16
	extended bool
}

// scanCodes are the physical keys of the named keys of input.key and of the letters and digits, at their places of a keyboard of
// 101 keys; the keyboard layout of the system gives each its character.
var scanCodes = map[string]physicalKey{
	"Enter": {0x1C, false}, "Tab": {0x0F, false}, "Escape": {0x01, false}, "Backspace": {0x0E, false},
	"Delete": {0x53, true}, "Space": {0x39, false}, "ArrowLeft": {0x4B, true}, "ArrowUp": {0x48, true},
	"ArrowRight": {0x4D, true}, "ArrowDown": {0x50, true}, "Home": {0x47, true}, "End": {0x4F, true},
	"PageUp": {0x49, true}, "PageDown": {0x51, true},
	"Q": {0x10, false}, "W": {0x11, false}, "E": {0x12, false}, "R": {0x13, false}, "T": {0x14, false}, "Y": {0x15, false},
	"U": {0x16, false}, "I": {0x17, false}, "O": {0x18, false}, "P": {0x19, false}, "A": {0x1E, false}, "S": {0x1F, false},
	"D": {0x20, false}, "F": {0x21, false}, "G": {0x22, false}, "H": {0x23, false}, "J": {0x24, false}, "K": {0x25, false},
	"L": {0x26, false}, "Z": {0x2C, false}, "X": {0x2D, false}, "C": {0x2E, false}, "V": {0x2F, false}, "B": {0x30, false},
	"N": {0x31, false}, "M": {0x32, false},
	"1": {0x02, false}, "2": {0x03, false}, "3": {0x04, false}, "4": {0x05, false}, "5": {0x06, false}, "6": {0x07, false},
	"7": {0x08, false}, "8": {0x09, false}, "9": {0x0A, false}, "0": {0x0B, false},
}

// modifierKeys are the physical keys of the modifiers of input.key in the order of their bits: Shift, Control, Alt for Option and
// the left Windows key for Command.
var modifierKeys = [...]physicalKey{{0x2A, false}, {0x1D, false}, {0x38, false}, {0x5B, true}}

// physicalOf is the physical key of the key name and the text that it types on a keyboard layout of the United States with
// modifiers, or false for a name that has no physical key.
func physicalOf(name string, modifiers uint) (physicalKey, string, bool) {
	if named, ok := namedKeys[name]; ok {
		return scanCodes[name], named.text, true
	}
	found, ok := characterKey(name)
	if !ok || found.code == "" {
		return physicalKey{}, "", false
	}
	shifted := modifiers&modifierShift != 0
	switch place := found.code[len(found.code)-1:]; {
	case found.code == "Key"+place && shifted:
		return scanCodes[place], place, true
	case found.code == "Key"+place:
		return scanCodes[place], strings.ToLower(place), true
	case shifted:
		// A digit with Shift types the symbol of the layout above it, which no text names here.
		return scanCodes[place], "", true
	}
	return scanCodes[place], place, true
}

// press is the flags of the down or the up of a physical key.
func (k physicalKey) press(down bool) keyEvent {
	flags := uint32(keyScanCode)
	if k.extended {
		flags |= keyExtended
	}
	if !down {
		flags |= keyUp
	}
	return keyEvent{scan: k.scan, flags: flags}
}

// systemKeys are the keyboard inputs of a key of input.key. A key with a physical key goes as its scan code when it has no text or
// its text is the text that the key types with its modifiers: a down presses the modifiers before the key, and an up releases the
// key before the modifiers. Any other text, and the character of a key without a physical key, goes as its UTF-16 units, which no
// modifier changes. A name that is neither a named key nor one character is refused.
func systemKeys(name, text string, modifiers uint, down bool) ([]keyEvent, platform.PointerResult) {
	key, types, physical := physicalOf(name, modifiers)
	if physical && (text == "" || text == types) {
		var events []keyEvent
		if down {
			for bit, modifier := range modifierKeys {
				if modifiers&(1<<bit) != 0 {
					events = append(events, modifier.press(true))
				}
			}
			return append(events, key.press(true)), platform.PointerDelivered
		}
		events = append(events, key.press(false))
		for bit := len(modifierKeys) - 1; bit >= 0; bit-- {
			if modifiers&(1<<bit) != 0 {
				events = append(events, modifierKeys[bit].press(false))
			}
		}
		return events, platform.PointerDelivered
	}
	if text == "" {
		found, ok := namedKeys[name]
		if !ok {
			if found, ok = characterKey(name); !ok {
				return nil, platform.PointerRejected
			}
		}
		text = found.text
		if text == "" {
			return nil, platform.PointerRejected
		}
	}
	flags := uint32(keyUnicode)
	if !down {
		flags |= keyUp
	}
	var events []keyEvent
	for _, unit := range utf16.Encode([]rune(text)) {
		events = append(events, keyEvent{scan: unit, flags: flags})
	}
	return events, platform.PointerDelivered
}

// keyRoute is how a key of input.key is delivered to window: through the system when window is the foreground window, refused
// while another window of the application is the foreground window, and through the DevTools protocol in an application that is
// not active.
type keyRoute int

const (
	keyBySystem keyRoute = iota
	keyRefused
	keyByProtocol
)

// routeKey is the route of a key to window, with the foreground window and whether that window belongs to this process.
func routeKey(window, foreground uintptr, foregroundOurs bool) keyRoute {
	switch {
	case foreground == window:
		return keyBySystem
	case foregroundOurs:
		return keyRefused
	}
	return keyByProtocol
}

// foregroundKeyRoute reads the foreground window and the route of a key to window. Call it on the UI thread.
func foregroundKeyRoute(window uintptr) keyRoute {
	// default: GetForegroundWindow sets no error that GetLastError reads, so its value is the whole answer.
	foreground, _, _ := procGetForegroundWindow.Call()
	return routeKey(window, foreground, foreground != 0 && windowProcess(foreground) == sys.GetCurrentProcessId())
}

// sendKeys gives the keyboard inputs to the system, which puts them in its input stream.
func sendKeys(events []keyEvent) error {
	if len(events) == 0 {
		return nil
	}
	inputs := make([]systemKeyInput, len(events))
	for i, event := range events {
		inputs[i] = systemKeyInput{kind: inputKeyboard, scan: event.scan, flags: event.flags}
	}
	sent, _, err := procSendInput.Call(uintptr(len(inputs)), uintptr(unsafe.Pointer(&inputs[0])), unsafe.Sizeof(inputs[0]))
	if int(sent) != len(inputs) {
		// The system refuses the input of a process whose integrity is below that of the foreground window (UIPI) without a reason.
		return fmt.Errorf("SendInput inserted %d of the %d keyboard inputs: %w", sent, len(inputs), err)
	}
	return nil
}
