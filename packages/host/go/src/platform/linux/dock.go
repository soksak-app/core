//go:build linux

package linux

// The system preferred language (host_api_dock.h) and the Dock menu. Linux has no Dock, so the host installs no Dock menu and its
// new window item is reached through the application menu; the reads of the Dock items return "not implemented on linux"
// (unsupported.go).

var mainSpPreferredLanguage func() *byte

func init() { bind("main_sp_preferred_language", &mainSpPreferredLanguage) }

// PreferredLanguage returns the main tag of the system preferred language. The caller decides whether that tag is a language of
// the contract table.
func (implementation) PreferredLanguage() (string, error) {
	tag := mainSpPreferredLanguage()
	if tag == nil {
		return "", nil
	}
	return ownedText(tag), nil
}

// InstallDock installs nothing: Linux has no Dock that holds a menu, so the new window item exists only in the application menu.
func (implementation) InstallDock(func()) error { return nil }
