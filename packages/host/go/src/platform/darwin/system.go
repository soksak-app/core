//go:build darwin

package darwin

import "syscall"

// OSVersion returns the product version of macOS, such as "26.6.2", from the kern.osproductversion sysctl.
func (implementation) OSVersion() (string, error) {
	return syscall.Sysctl("kern.osproductversion")
}

// SelectDisplayBackend selects nothing: macOS has one window system, so there is no display backend to select.
func (implementation) SelectDisplayBackend() error { return nil }

// CheckDisplay checks nothing: macOS has one window system, so the display that the framework opened is the one that the host
// needs.
func (implementation) CheckDisplay() error { return nil }

// ApplicationActive reports whether the application is the active application (sp_application_active of window_facts.h).
func (implementation) ApplicationActive() (bool, error) {
	return bool(native.MainSpApplicationActive()), nil
}
