//go:build windows

package windows

// InstantWindowResize changes nothing for the process. Windows sends a window its new size at once, and the animation of a maximize or
// a minimize is a transition of the desktop window manager that each window has on its own, so no setting before the first window
// shortens it; the preparation of each window turns its transitions off (docs/spec/hosts.md#windows-state).
func (implementation) InstantWindowResize() error {
	return nil
}
