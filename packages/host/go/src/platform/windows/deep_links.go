//go:build windows

package windows

// The deep links of Windows. Windows opens an address of a URL scheme by starting the program that the key
// HKEY_CURRENT_USER\Software\Classes\<scheme> of the user names, with the address as an argument (Registering an Application to a
// URI Scheme), so the host registers its program there at each start and reads the address of its start from the application
// arguments (docs/spec/hosts.md#application-arguments). Each such start is a new process: a process that finds a running process
// of the same application identifier delivers its address to that process and ends.
//
// The running process owns a message-only window whose class name holds the application identifier, and a later process sends it
// the address in a WM_COPYDATA message, as the GPUI adapter does with the same class name and tag. The framework hooks for a single
// instance (the option of Wails, the lock of mygo) act when the framework starts, after the host took the lock of the configuration
// directory, so a later start would stop at that lock before it could deliver its address; the host therefore delivers the address
// before it opens the configuration directory.

import (
	"errors"
	"fmt"
	"os"
	"syscall"
	"unicode/utf16"
	"unsafe"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// deepLinkTag is the tag of a WM_COPYDATA message that carries a deep link, SOKL in ASCII.
const deepLinkTag = 0x534f4b4c

// deepLinkSendWait is the time in milliseconds that a later process waits for the running process to take its address.
const deepLinkSendWait = 5000

const (
	wmCopyData       = 0x004A
	smtoAbortIfHung  = 0x0002
	deepLinkAccepted = 1
)

var (
	procFindWindowExW       = user32.NewProc("FindWindowExW")
	procSendMessageTimeoutW = user32.NewProc("SendMessageTimeoutW")
)

// copyData is COPYDATASTRUCT.
type copyData struct {
	tag    uintptr
	size   uint32
	values uintptr
}

// deepLinkOpened is the receiver of the deep links of the window of this process.
var deepLinkOpened func(url string)

// deepLinkClass is the class name of the window that receives the deep links of the application identifier.
func deepLinkClass(identifier string) string {
	return "soksak-deep-links-" + identifier
}

// registerDeepLinkScheme registers the running program as the program of scheme for the current user.
func registerDeepLinkScheme(scheme string) error {
	program, err := os.Executable()
	if err != nil {
		return fmt.Errorf("the program path is unknown: %w", err)
	}
	root := `Software\Classes\` + scheme
	for _, key := range []struct {
		path   string
		values [][2]string
	}{
		{root, [][2]string{{"", "URL:" + scheme}, {"URL Protocol", ""}}},
		{root + `\shell\open\command`, [][2]string{{"", `"` + program + `" "%1"`}}},
	} {
		opened, _, err := registry.CreateKey(registry.CURRENT_USER, key.path, registry.SET_VALUE)
		if err != nil {
			return fmt.Errorf("registry key %s: %w", key.path, err)
		}
		for _, value := range key.values {
			if err = opened.SetStringValue(value[0], value[1]); err != nil {
				break
			}
		}
		closed := opened.Close()
		if err != nil {
			return fmt.Errorf("registry key %s: %w", key.path, err)
		}
		if closed != nil {
			return fmt.Errorf("registry key %s: close: %w", key.path, closed)
		}
	}
	return nil
}

// runningDeepLinkWindow is the deep link window of another process of the application identifier, or 0.
func runningDeepLinkWindow(identifier string) (uintptr, error) {
	class, err := sys.UTF16PtrFromString(deepLinkClass(identifier))
	if err != nil {
		return 0, err
	}
	// FindWindowExW answers 0 both when no window has the class, which leaves the error of the thread at the zero that the call of
	// Go sets before it, and when the search fails, whose error is reported.
	window, _, callErr := procFindWindowExW.Call(hwndMessage, 0, uintptr(unsafe.Pointer(class)), 0)
	if window == 0 && callErr != sys.Errno(0) {
		return 0, fmt.Errorf("the deep link window of %s cannot be found: %w", identifier, callErr)
	}
	return window, nil
}

// deepLinkAddress is the address that another process sent as UTF-16 units, or the reason that the units are no UTF-16 text: a code
// unit without its pair names no character, so the address is refused rather than delivered with a replaced character.
func deepLinkAddress(units []uint16) (string, error) {
	for at := 0; at < len(units); at++ {
		unit := units[at]
		switch {
		case unit >= 0xD800 && unit < 0xDC00 && at+1 < len(units) && units[at+1] >= 0xDC00 && units[at+1] < 0xE000:
			at++
		case unit >= 0xD800 && unit < 0xE000:
			return "", fmt.Errorf("an address of another process is no UTF-16 text: the code unit %#04x at %d has no pair", unit, at)
		}
	}
	return string(utf16.Decode(units)), nil
}

// sendDeepLink sends address to the deep link window of the running process.
func sendDeepLink(window uintptr, address string) error {
	units, err := sys.UTF16FromString(address)
	if err != nil {
		return fmt.Errorf("deep link %q: %w", address, err)
	}
	units = units[:len(units)-1]
	data := copyData{tag: deepLinkTag, size: uint32(len(units) * 2)}
	if len(units) > 0 {
		data.values = uintptr(unsafe.Pointer(&units[0]))
	}
	var answer uintptr
	sent, _, err := procSendMessageTimeoutW.Call(window, wmCopyData, 0, uintptr(unsafe.Pointer(&data)), smtoAbortIfHung, deepLinkSendWait,
		uintptr(unsafe.Pointer(&answer)))
	if sent == 0 || answer != deepLinkAccepted {
		return fmt.Errorf("the running process did not take the deep link within %d ms: %v", deepLinkSendWait, err)
	}
	return nil
}

// deepLinkProcedure is the procedure of the deep link window: a WM_COPYDATA message with the tag carries one address in UTF-16.
func deepLinkProcedure(window, message, wParam, lParam uintptr) uintptr {
	if message == wmCopyData {
		var data copyData
		// default: RtlMoveMemory returns nothing and sets no error.
		procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&data)), lParam, unsafe.Sizeof(data))
		if data.tag == deepLinkTag {
			units := make([]uint16, data.size/2)
			if len(units) > 0 {
				// default: RtlMoveMemory returns nothing and sets no error.
				procRtlMoveMemory.Call(uintptr(unsafe.Pointer(&units[0])), data.values, uintptr(len(units)*2))
			}
			address, err := deepLinkAddress(units)
			switch {
			case err != nil:
				logError("deep link", err.Error())
			case deepLinkOpened != nil:
				deepLinkOpened(address)
			}
			return deepLinkAccepted
		}
	}
	// default: DefWindowProcW answers the result of the message and sets no error.
	result, _, _ := procDefWindowProcW.Call(window, message, wParam, lParam)
	return result
}

// ReceiveDeepLinks registers the program for scheme and makes this process receive the deep links of the application identifier
// that later starts deliver, through opened. When another process of the identifier receives them, a start with an address sends it
// there and answers true, so the caller ends the start; a start without an address answers false and receives none. Call it on the
// UI thread, whose message loop dispatches the messages of the window.
func (implementation) ReceiveDeepLinks(identifier, scheme, address string, opened func(url string)) (platform.DeepLinkStart, error) {
	if err := registerDeepLinkScheme(scheme); err != nil {
		return 0, fmt.Errorf("deep link scheme: %w", err)
	}
	running, err := runningDeepLinkWindow(identifier)
	if err != nil {
		return 0, err
	}
	if running != 0 {
		if address == "" {
			return platform.DeepLinksElsewhere, nil
		}
		if err := sendDeepLink(running, address); err != nil {
			return 0, err
		}
		return platform.DeepLinkDelivered, nil
	}
	if deepLinkOpened != nil {
		return 0, errors.New("the deep links are received twice")
	}
	deepLinkOpened = opened
	if _, err := createMessageWindow(deepLinkClass(identifier), syscall.NewCallback(deepLinkProcedure)); err != nil {
		deepLinkOpened = nil
		return 0, fmt.Errorf("the deep link window: %w", err)
	}
	return platform.DeepLinksReceived, nil
}
