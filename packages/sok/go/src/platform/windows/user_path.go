//go:build windows

package windows

// The home of the person, the user configuration folder, the owner of a folder and the user variable Path of Windows, which the
// setup operations use (docs/spec/cli.md#user-path-registration).

import (
	"fmt"
	"os"
	"path/filepath"
	"unsafe"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// HomeVariable is USERPROFILE, the folder of the profile of the user, which Windows sets in every logon and which the programs of
// Windows and claude take as the home; HOME is no variable of Windows.
func (windows) HomeVariable() string { return "USERPROFILE" }

// RegisteredSok accepts every sok: Windows has no application bundle, and the application folder is a folder of the person, so the
// running sok is registered as it is.
func (windows) RegisteredSok(string) error { return nil }

// UserPath is nil: the user PATH registration of Windows is the user variable Path (UserPathVariable).
func (windows) UserPath() error { return nil }

// UserPathVariable is the value Path of HKCU\Environment.
func (windows) UserPathVariable() platform.UserPathVariable { return userPathVariable{} }

// OwnsFolder reports whether the owner of the folder at path, read without following a reparse point at path, is the user of the
// token of this process.
func (windows) OwnsFolder(path string) (bool, error) {
	name, err := sys.UTF16PtrFromString(path)
	if err != nil {
		return false, &os.PathError{Op: "owner", Path: path, Err: err}
	}
	handle, err := sys.CreateFile(name, sys.READ_CONTROL, sys.FILE_SHARE_READ|sys.FILE_SHARE_WRITE|sys.FILE_SHARE_DELETE, nil,
		sys.OPEN_EXISTING, sys.FILE_FLAG_BACKUP_SEMANTICS|sys.FILE_FLAG_OPEN_REPARSE_POINT, 0)
	if err != nil {
		return false, &os.PathError{Op: "open", Path: path, Err: err}
	}
	defer sys.CloseHandle(handle)
	descriptor, err := sys.GetSecurityInfo(handle, sys.SE_FILE_OBJECT, sys.OWNER_SECURITY_INFORMATION)
	if err != nil {
		return false, &os.PathError{Op: "owner", Path: path, Err: err}
	}
	owner, _, err := descriptor.Owner()
	if err != nil {
		return false, &os.PathError{Op: "owner", Path: path, Err: err}
	}
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return false, fmt.Errorf("the user of this process: %w", err)
	}
	return owner.Equals(user.User.Sid), nil
}

// UserConfigFolder is APPDATA of the environment when it is an absolute path, else AppData\Roaming of the home, the folder that
// os.UserConfigDir of Go names.
func (windows) UserConfigFolder(home string, variables map[string]string) (string, error) {
	if folder := variables["APPDATA"]; filepath.IsAbs(folder) {
		return folder, nil
	}
	// default: a missing, empty or relative APPDATA selects the roaming folder of the profile.
	return filepath.Join(home, "AppData", "Roaming"), nil
}

// userPathVariable is the value Path of HKCU\Environment.
type userPathVariable struct{}

// Read reads the value without expanding its references; a missing key or value is absent.
func (userPathVariable) Read() (string, bool, bool, error) {
	key, err := registry.OpenKey(registry.CURRENT_USER, "Environment", registry.QUERY_VALUE)
	if err == registry.ErrNotExist {
		return "", false, false, nil
	}
	if err != nil {
		return "", false, false, fmt.Errorf(`HKCU\Environment: %w`, err)
	}
	defer key.Close()
	value, kind, err := key.GetStringValue("Path")
	if err == registry.ErrNotExist {
		return "", false, false, nil
	}
	if err != nil {
		return "", false, false, fmt.Errorf(`HKCU\Environment\Path: %w`, err)
	}
	return value, kind == registry.EXPAND_SZ, true, nil
}

// Write stores the value as REG_EXPAND_SZ or REG_SZ and announces the change with WM_SETTINGCHANGE "Environment", so Explorer
// rebuilds its environment from the registry.
func (userPathVariable) Write(value string, expands bool) error {
	key, _, err := registry.CreateKey(registry.CURRENT_USER, "Environment", registry.SET_VALUE)
	if err != nil {
		return fmt.Errorf(`HKCU\Environment: %w`, err)
	}
	if expands {
		err = key.SetExpandStringValue("Path", value)
	} else {
		err = key.SetStringValue("Path", value)
	}
	if closeErr := key.Close(); err == nil {
		err = closeErr
	}
	if err != nil {
		return fmt.Errorf(`HKCU\Environment\Path: %w`, err)
	}
	return announceEnvironment()
}

// sendMessageTimeout is SendMessageTimeoutW of user32, which x/sys/windows does not declare.
var sendMessageTimeout = sys.NewLazySystemDLL("user32.dll").NewProc("SendMessageTimeoutW")

// announceEnvironment sends WM_SETTINGCHANGE with "Environment" to every top-level window and waits at most 5 s for each, ending at
// a window that does not answer.
func announceEnvironment() error {
	const (
		broadcast       = 0xffff
		wmSettingChange = 0x001A
		abortIfHung     = 0x0002
		timeoutMillis   = 5000
	)
	parameter, err := sys.UTF16PtrFromString("Environment")
	if err != nil {
		return err
	}
	var result uintptr
	if done, _, callErr := sendMessageTimeout.Call(broadcast, wmSettingChange, 0, uintptr(unsafe.Pointer(parameter)), abortIfHung,
		timeoutMillis, uintptr(unsafe.Pointer(&result))); done == 0 {
		return fmt.Errorf("announce the change of the environment: %w", callErr)
	}
	return nil
}
