//go:build linux

package linux

// The system facts of Linux (host_api_system.h).

var mainSpApplicationActive func() bool

func init() { bind("main_sp_application_active", &mainSpApplicationActive) }

// ApplicationActive reports whether a window of the application holds the focus of the window manager.
func (implementation) ApplicationActive() (bool, error) {
	return mainSpApplicationActive(), nil
}
