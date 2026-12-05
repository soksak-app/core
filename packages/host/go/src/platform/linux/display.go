//go:build linux

package linux

// The selection and the check of the X11 display of the start of the host (docs/spec/hosts.md#x11-display): the function
// `gdk_set_allowed_backends` of GDK, which the native library links, and the function `sp_x11_display_check` of the native library
// (x11_display.h).

import "errors"

var (
	gdkSetAllowedBackends func(backends string)
	mainSpX11DisplayCheck func() *byte
)

func init() {
	bind("gdk_set_allowed_backends", &gdkSetAllowedBackends)
	bind("main_sp_x11_display_check", &mainSpX11DisplayCheck)
}

// SelectDisplayBackend allows only the X11 backend of GDK. Call it before the framework initializes GTK, which opens the display
// with the allowed backends.
func (implementation) SelectDisplayBackend() error {
	if err := ensureNative(); err != nil {
		return err
	}
	gdkSetAllowedBackends("x11")
	return nil
}

// CheckDisplay checks that the default display that the framework opened is an X11 display; otherwise it returns the error of the
// library, which names the display type that it found or states that no display is open. Call it on the main thread after the
// framework started GTK, before the host opens a window.
func (implementation) CheckDisplay() error {
	if err := ensureNative(); err != nil {
		return err
	}
	if failure := mainSpX11DisplayCheck(); failure != nil {
		return errors.New(ownedText(failure))
	}
	return nil
}
