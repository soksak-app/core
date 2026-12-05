//go:build linux

package linux

// The mouse button watch of the main thread (host_api_mouse_buttons.h).

import "errors"

var watchButtons func() bool

func init() { bind("watchButtons", &watchButtons) }

// buttonsReceiver is the function that receives the mouse button mask. There is one watch per process, so only one is kept.
var buttonsReceiver func(uint64)

// mouseButtonsChanged is the callback mouse_buttons_changed.
func mouseButtonsChanged(_ uintptr, mask uint64) {
	if buttonsReceiver == nil {
		panic("native callback mouse_buttons_changed arrived before the start of the mouse button watch")
	}
	buttonsReceiver(mask)
}

// WatchButtons installs the watch with watchButtons of the library, which runs it on the main thread; the library delivers each
// mask through the host callback mouse_buttons_changed.
func (implementation) WatchButtons(changed func(mask uint64)) error {
	if buttonsReceiver != nil {
		return errors.New("the mouse buttons are already watched")
	}
	buttonsReceiver = changed
	if !watchButtons() {
		buttonsReceiver = nil
		return errors.New("the X server did not select the raw button events of XInput2 for the mouse button watch")
	}
	return nil
}
