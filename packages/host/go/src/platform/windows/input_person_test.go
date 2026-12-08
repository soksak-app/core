//go:build windows && diagnostics

package windows

import (
	"reflect"
	"testing"
	"unsafe"
)

// contract: platform.windows.person-action.moves-before-press-or-scroll
func TestTheActionOfAPersonMovesToThePointBeforeItPressesOrScrolls(t *testing.T) {
	screen := desktop{left: -1920, top: 0, width: 3840, height: 1080}
	const place = mouseMove | mouseAbsolute | mouseVirtualDesk
	at := personEvent{dx: absolute(100+1920, 3840), dy: absolute(200, 1080)}
	with := func(flags uint32, data int32) personEvent {
		event := at
		event.flags, event.data = flags, data
		return event
	}
	cases := map[string][]personEvent{
		"move":   {with(place, 0)},
		"press":  {with(place, 0), with(place|mouseLeftDown, 0), with(place|mouseLeftUp, 0)},
		"scroll": {with(place, 0), with(place|mouseWheel, -wheelDelta)},
	}
	for action, want := range cases {
		events, err := personEvents(action, 100, 200, screen)
		if err != nil || !reflect.DeepEqual(events, want) {
			t.Fatalf("%s gave %v, %v, want %v", action, events, err, want)
		}
	}
}

// contract: platform.windows.person-action.refuses-an-unknown-action-and-an-empty-desktop
func TestTheActionOfAPersonRefusesAnUnknownActionAndADesktopWithoutSize(t *testing.T) {
	if _, err := personEvents("drag", 1, 1, desktop{width: 10, height: 10}); err == nil || err.Error() != "action must be press, move or scroll" {
		t.Fatalf("an unknown action answered %v", err)
	}
	if _, err := personEvents("move", 1, 1, desktop{}); err == nil || err.Error() != "the virtual desktop has no size" {
		t.Fatalf("a desktop without size answered %v", err)
	}
	if err := (implementation{}).DispatchPersonInput(0, "press\x00", 1, 1); err == nil || err.Error() != "action must be press, move or scroll" {
		t.Fatalf("an action with NUL answered %v", err)
	}
}

// contract: platform.windows.person-action.absolute-coordinate-names-its-pixel
func TestTheAbsoluteCoordinateOfAPixelNamesThatPixel(t *testing.T) {
	for _, length := range []int32{1, 7, 1080, 1366, 3840, 7680} {
		for offset := int32(0); offset < length; offset++ {
			n := absolute(offset, length)
			if n < 0 || n > 65535 || int32(int64(n)*int64(length)/65536) != offset {
				t.Fatalf("the pixel %d of %d has the coordinate %d, which names the pixel %d", offset, length, n, int64(n)*int64(length)/65536)
			}
		}
	}
}

// contract: platform.windows.person-action.window-not-shown-or-not-in-front
func TestTheActionOfAPersonKeepsTheAnswersOfAWindowThatIsNotShownOrNotInFront(t *testing.T) {
	cases := []struct {
		action            string
		shown, foreground bool
		want              string
	}{
		{"move", false, true, "the window is not shown"},
		{"press", false, true, "the window is not shown"},
		{"press", true, false, "a press of a person reaches only the key window"},
		{"move", true, false, ""},
		{"scroll", true, false, ""},
		{"press", true, true, ""},
	}
	for _, c := range cases {
		err := personRefusal(c.action, c.shown, c.foreground)
		if (err == nil) != (c.want == "") || err != nil && err.Error() != c.want {
			t.Fatalf("%s shown %v foreground %v answered %v, want %q", c.action, c.shown, c.foreground, err, c.want)
		}
	}
}

// contract: platform.windows.input.send-input-has-the-layout-of-the-system
func TestTheMouseInputHasTheLayoutOfINPUT(t *testing.T) {
	var input systemMouseInput
	if unsafe.Sizeof(input) != 40 || unsafe.Offsetof(input.dx) != 8 || unsafe.Offsetof(input.extra) != 32 {
		t.Fatalf("the INPUT has size %d, dx at %d and dwExtraInfo at %d, want 40, 8 and 32", unsafe.Sizeof(input),
			unsafe.Offsetof(input.dx), unsafe.Offsetof(input.extra))
	}
}
