//go:build windows

package windows

import (
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.windows.input.key-of-the-foreground-window-goes-through-the-system
func TestAKeyOfAPersonGoesAsItsScanCodeWithItsModifiersAroundIt(t *testing.T) {
	down, result := systemKeys("a", "", modifierControl|modifierShift, true)
	want := []keyEvent{{0x2A, keyScanCode}, {0x1D, keyScanCode}, {0x1E, keyScanCode}}
	if result != platform.PointerDelivered || !reflect.DeepEqual(down, want) {
		t.Fatalf("the down of Control Shift A gave %v %v, want %v", down, result, want)
	}
	up, _ := systemKeys("a", "", modifierControl|modifierShift, false)
	want = []keyEvent{{0x1E, keyScanCode | keyUp}, {0x1D, keyScanCode | keyUp}, {0x2A, keyScanCode | keyUp}}
	if !reflect.DeepEqual(up, want) {
		t.Fatalf("the up of Control Shift A gave %v, want %v", up, want)
	}
	command, _ := systemKeys("ArrowLeft", "", modifierCommand, true)
	want = []keyEvent{{0x5B, keyScanCode | keyExtended}, {0x4B, keyScanCode | keyExtended}}
	if !reflect.DeepEqual(command, want) {
		t.Fatalf("Command with the left arrow gave %v, want %v", command, want)
	}
}

// contract: platform.windows.input.key-of-the-foreground-window-goes-through-the-system
func TestAKeyWhoseTextItsKeyTypesGoesAsItsScanCodeSoTheInputMethodComposesIt(t *testing.T) {
	cases := []struct {
		name, text string
		modifiers  uint
		scan       uint16
	}{
		{"r", "r", 0, 0x13},
		{"R", "R", modifierShift, 0x13},
		{"k", "", 0, 0x25},
		{"7", "7", 0, 0x08},
		{"Enter", "\r", 0, 0x1C},
		{"Space", " ", 0, 0x39},
	}
	for _, c := range cases {
		events, result := systemKeys(c.name, c.text, c.modifiers, true)
		last := events[len(events)-1]
		if result != platform.PointerDelivered || last.scan != c.scan || last.flags&keyScanCode == 0 {
			t.Fatalf("%q with text %q gave %v %v, want the scan code %#x", c.name, c.text, events, result, c.scan)
		}
	}
}

// contract: platform.windows.input.key-of-the-foreground-window-goes-through-the-system
func TestATextThatNoPhysicalKeyTypesGoesAsItsUnicodeUnits(t *testing.T) {
	cases := []struct {
		name, text string
		modifiers  uint
		units      []uint16
	}{
		{"a", "가", 0, []uint16{0xAC00}},
		{"r", "R", 0, []uint16{'R'}},
		{"1", "!", modifierShift, []uint16{'!'}},
		{".", "", 0, []uint16{'.'}},
		{"😀", "", 0, []uint16{0xD83D, 0xDE00}},
	}
	for _, c := range cases {
		for _, down := range []bool{true, false} {
			events, result := systemKeys(c.name, c.text, c.modifiers, down)
			flags := uint32(keyUnicode)
			if !down {
				flags |= keyUp
			}
			want := make([]keyEvent, len(c.units))
			for i, unit := range c.units {
				want[i] = keyEvent{unit, flags}
			}
			if result != platform.PointerDelivered || !reflect.DeepEqual(events, want) {
				t.Fatalf("%q with text %q down %v gave %v %v, want %v", c.name, c.text, down, events, result, want)
			}
		}
	}
}

// contract: platform.windows.input.system-key-name-must-name-a-key
func TestAKeyNameThatIsNoKeyIsRefused(t *testing.T) {
	if _, result := systemKeys("NotAKey", "", 0, true); result != platform.PointerRejected {
		t.Fatalf("an unknown key name answered %v", result)
	}
}

// contract: platform.windows.input.key-route-follows-the-foreground-window
func TestAKeyGoesThroughTheSystemOnlyToTheForegroundWindow(t *testing.T) {
	if route := routeKey(5, 5, true); route != keyBySystem {
		t.Fatalf("a key to the foreground window took the route %v", route)
	}
	if route := routeKey(5, 6, true); route != keyRefused {
		t.Fatalf("a key while another window of the application is in front took the route %v", route)
	}
	if route := routeKey(5, 6, false); route != keyByProtocol {
		t.Fatalf("a key while another application is in front took the route %v", route)
	}
	if route := routeKey(5, 0, false); route != keyByProtocol {
		t.Fatalf("a key while no window is in front took the route %v", route)
	}
}

// contract: platform.windows.input.send-input-has-the-layout-of-the-system
func TestTheKeyboardInputHasTheLayoutOfINPUT(t *testing.T) {
	var input systemKeyInput
	if unsafe.Sizeof(input) != 40 || unsafe.Offsetof(input.virtual) != 8 || unsafe.Offsetof(input.extra) != 24 {
		t.Fatalf("the INPUT has size %d, wVk at %d and dwExtraInfo at %d, want 40, 8 and 24", unsafe.Sizeof(input),
			unsafe.Offsetof(input.virtual), unsafe.Offsetof(input.extra))
	}
}
