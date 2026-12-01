package host

import (
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// windowOrder keeps the window that the host last put in front above a window whose first show comes after that front. A
// framework can show a new window after its first screen, as the mygo frontend does, which can come after a later request put
// another window in front; the show orders the new window above every window of the application (sp_window_show), so the host
// puts the fronted window in front again after that show, and the latest request keeps the front.
type windowOrder struct {
	mu sync.Mutex
	// fronts counts the windows that the host put in front, and front is the last of them.
	fronts uint64
	front  *Surfaces
	// opened holds, for each new window that has not shown, its surfaces and the count of fronts when it opened.
	opened map[platform.Window]openedWindow
}

type openedWindow struct {
	surfaces *Surfaces
	fronts   uint64
}

var order = windowOrder{opened: map[platform.Window]openedWindow{}}

// open records a new window before its first show.
func (o *windowOrder) open(s *Surfaces, window platform.Window) {
	o.mu.Lock()
	defer o.mu.Unlock()
	o.opened[window] = openedWindow{surfaces: s, fronts: o.fronts}
}

// fronted records a window that the host put in front.
func (o *windowOrder) fronted(s *Surfaces) {
	o.mu.Lock()
	defer o.mu.Unlock()
	o.fronts++
	o.front = s
}

// closed forgets a window that closes.
func (o *windowOrder) closed(s *Surfaces) {
	o.mu.Lock()
	defer o.mu.Unlock()
	if o.front == s {
		o.front = nil
	}
	for window, opened := range o.opened {
		if opened.surfaces == s {
			delete(o.opened, window)
		}
	}
}

// shown ends the record of a window that showed and returns the window to put in front again: the last fronted window when the
// host put it in front after the shown window opened, and nil otherwise.
func (o *windowOrder) shown(window platform.Window) *Surfaces {
	o.mu.Lock()
	defer o.mu.Unlock()
	opened, ok := o.opened[window]
	if !ok {
		return nil
	}
	delete(o.opened, window)
	if o.front == nil || o.fronts == opened.fronts || o.front == opened.surfaces {
		return nil
	}
	return o.front
}
