//go:build darwin

package darwin

// The mouse button watch of the Go module against the answers of the native library. The library installs AppKit event monitors
// on the main thread, which a test of this package does not run, so the test replaces the bound function with one that answers as
// the library answers and calls the change function of the library itself.

import "testing"

// A watch that the library refuses keeps no receiver, so a later watch can start; a started watch hands each mask of the library
// to its receiver, the first at its start; and a second watch is refused.
// contract: platform.darwin.mouse-button-watch-reports-the-mask-at-its-start
func TestTheButtonWatchHandsTheMasksOfTheLibraryToItsReceiver(t *testing.T) {
	savedWatch, savedReceiver := native.WatchButtons, buttonsReceiver
	t.Cleanup(func() { native.WatchButtons, buttonsReceiver = savedWatch, savedReceiver })
	buttonsReceiver = nil
	native.WatchButtons = func() bool { return false }
	if err := (implementation{}).WatchButtons(func(uint64) {}); err == nil || err.Error() != "AppKit did not install the mouse button event monitors (sp_mouse_buttons_watch must run once on the main thread)" {
		t.Fatalf("a refused watch answered %v", err)
	}
	var masks []uint64
	native.WatchButtons = func() bool {
		// The library reports the mask of the held buttons at the start of the watch.
		goHost_mouse_buttons_changed(0, 1)
		return true
	}
	if err := (implementation{}).WatchButtons(func(mask uint64) { masks = append(masks, mask) }); err != nil {
		t.Fatalf("a watch after a refused one answered %v", err)
	}
	goHost_mouse_buttons_changed(0, 5)
	if len(masks) != 2 || masks[0] != 1 || masks[1] != 5 {
		t.Fatalf("the receiver received the masks %v, want 1 at the start and then 5", masks)
	}
	if err := (implementation{}).WatchButtons(func(uint64) {}); err == nil || err.Error() != "the mouse buttons are already watched" {
		t.Fatalf("a second watch answered %v", err)
	}
}
