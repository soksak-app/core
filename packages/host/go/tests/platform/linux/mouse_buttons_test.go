//go:build linux

package linux

// The mouse button watch of the Linux module (src/platform/linux/mouse_buttons.go) against the raw button events of XInput2 on the
// X server of the test.

import (
	"slices"
	"sync"
	"testing"
)

// The watch reports the mask of the held buttons at its start, which is empty while no button of the X server is held, and the
// process holds one watch: a second watch is refused.
// contract: platform.linux.mouse-button-watch-reports-the-mask-at-its-start
func TestTheButtonWatchReportsTheHeldButtonsAtItsStart(t *testing.T) {
	system := current(t)
	var lock sync.Mutex
	var masks []uint64
	if err := system.WatchButtons(func(mask uint64) {
		lock.Lock()
		masks = append(masks, mask)
		lock.Unlock()
	}); err != nil {
		t.Fatal(err)
	}
	lock.Lock()
	got := slices.Clone(masks)
	lock.Unlock()
	if !slices.Equal(got, []uint64{0}) {
		t.Fatalf("the start of the watch reported the masks %v, want one empty mask", got)
	}
	if err := system.WatchButtons(func(uint64) {}); err == nil || err.Error() != "the mouse buttons are already watched" {
		t.Fatalf("a second watch answered %v", err)
	}
}
