//go:build windows

package windows

// The application identifier of the process on Windows. Windows groups the windows of a process on the taskbar, shows its jump
// list and names the sender of its toasts by the AppUserModelID of the process (Application User Model IDs), so the host sets its
// application identifier as that ID before a window opens. A program that is not installed as a package shows a toast only under
// an ID that the current user registered under HKEY_CURRENT_USER\Software\Classes\AppUserModelId, so the host writes that key at
// each start, as the deep link scheme is written at each start.

import (
	"fmt"
	"strings"
	"sync"
	"unicode"
	"unicode/utf8"
	"unsafe"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

// applicationDisplayName is the name with which Windows shows the application as the sender of its toasts.
const applicationDisplayName = "soksak"

// applicationIdentifierMaximum is the longest AppUserModelID that Windows accepts.
const applicationIdentifierMaximum = 128

var procSetCurrentProcessExplicitAppUserModelID = sys.NewLazySystemDLL("shell32.dll").NewProc("SetCurrentProcessExplicitAppUserModelID")

var (
	applicationIdentifierMu sync.Mutex
	// applicationIdentifier is the identifier that the host set for the process.
	applicationIdentifier string
)

// checkApplicationIdentifier checks that identifier is an AppUserModelID: 1 to 128 characters without a space or a control
// character.
func checkApplicationIdentifier(identifier string) error {
	length := utf8.RuneCountInString(identifier)
	if length == 0 || length > applicationIdentifierMaximum || strings.IndexFunc(identifier, func(r rune) bool {
		return unicode.IsSpace(r) || unicode.IsControl(r)
	}) >= 0 {
		return fmt.Errorf("application identifier %q is not 1 to %d characters without a space or a control character", identifier,
			applicationIdentifierMaximum)
	}
	return nil
}

// applicationRegistrationKey is the registry key of the current user that registers identifier for toasts.
func applicationRegistrationKey(identifier string) string {
	return `Software\Classes\AppUserModelId\` + identifier
}

// registerApplication writes the display name of identifier under its registration key of the current user.
func registerApplication(identifier string) error {
	path := applicationRegistrationKey(identifier)
	key, _, err := registry.CreateKey(registry.CURRENT_USER, path, registry.SET_VALUE)
	if err != nil {
		return fmt.Errorf("registry key %s: %w", path, err)
	}
	written := key.SetStringValue("DisplayName", applicationDisplayName)
	closed := key.Close()
	if written != nil {
		return fmt.Errorf(`registry value %s\DisplayName: %w`, path, written)
	}
	if closed != nil {
		return fmt.Errorf("registry key %s: close: %w", path, closed)
	}
	return nil
}

// SetApplicationIdentifier sets identifier as the AppUserModelID of the process and registers it for toasts. A second call with
// another identifier is refused, because the windows, the jump list and the toasts of one process have one identifier.
func (implementation) SetApplicationIdentifier(identifier string) error {
	if err := checkApplicationIdentifier(identifier); err != nil {
		return err
	}
	applicationIdentifierMu.Lock()
	defer applicationIdentifierMu.Unlock()
	if applicationIdentifier != "" {
		if applicationIdentifier == identifier {
			return nil
		}
		return fmt.Errorf("the application identifier is %q and cannot become %q", applicationIdentifier, identifier)
	}
	if err := registerApplication(identifier); err != nil {
		return err
	}
	text, err := sys.UTF16PtrFromString(identifier)
	if err != nil {
		return fmt.Errorf("application identifier %q: %w", identifier, err)
	}
	// default: the function reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procSetCurrentProcessExplicitAppUserModelID.Call(uintptr(unsafe.Pointer(text))); failedResult(result) {
		return resultError("SetCurrentProcessExplicitAppUserModelID", result)
	}
	applicationIdentifier = identifier
	return nil
}

// currentApplicationIdentifier is the identifier that the host set, or an error that names the operation that needs it.
func currentApplicationIdentifier(operation string) (string, error) {
	applicationIdentifierMu.Lock()
	defer applicationIdentifierMu.Unlock()
	if applicationIdentifier == "" {
		return "", fmt.Errorf("%s needs the application identifier, which the host has not set", operation)
	}
	return applicationIdentifier, nil
}
