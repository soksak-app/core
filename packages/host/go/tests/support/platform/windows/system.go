//go:build windows

package windows

import (
	"fmt"
	"os"
	"strings"
	"testing"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"

	"github.com/soksak-app/core/packages/host/go/tests/support/platform"
)

type system struct{}

func init() { platform.Register(system{}) }

// regOverridePredefKey is RegOverridePredefKey of advapi32, which x/sys/windows does not declare.
var regOverridePredefKey = sys.NewLazySystemDLL("advapi32.dll").NewProc("RegOverridePredefKey")

// currentUser is HKEY_CURRENT_USER as a handle of the process, the value 0x80000001 of a LONG extended to the width of a handle;
// RegOverridePredefKey takes only that form.
const currentUser = ^uintptr(0x7FFFFFFE)

// overrideCurrentUser maps HKEY_CURRENT_USER of this process to key, or back to the key of the user for key 0.
func overrideCurrentUser(key sys.Handle) error {
	if code, _, _ := regOverridePredefKey.Call(currentUser, uintptr(key)); code != 0 {
		return fmt.Errorf("RegOverridePredefKey: %w", sys.Errno(code))
	}
	return nil
}

// IsolateUserEnvironment maps HKEY_CURRENT_USER of the test process to a new key under the key of the user with an empty
// Environment key, so the user variable Path that the registration writes is the one of the test, and removes the key at the end
// of the test.
func (system) IsolateUserEnvironment(t testing.TB) {
	t.Helper()
	name := fmt.Sprintf(`Software\soksak-test-%d-%s`, os.Getpid(), strings.ReplaceAll(t.Name(), "/", "-"))
	key, _, err := registry.CreateKey(registry.CURRENT_USER, name, registry.ALL_ACCESS)
	if err != nil {
		t.Fatal(err)
	}
	environment, _, err := registry.CreateKey(key, "Environment", registry.ALL_ACCESS)
	if err != nil {
		t.Fatal(err)
	}
	if err := environment.Close(); err != nil {
		t.Fatal(err)
	}
	if err := overrideCurrentUser(sys.Handle(key)); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := overrideCurrentUser(0); err != nil {
			t.Error(err)
		}
		if err := key.Close(); err != nil {
			t.Error(err)
		}
		for _, sub := range []string{name + `\Environment`, name} {
			if err := registry.DeleteKey(registry.CURRENT_USER, sub); err != nil {
				t.Error(err)
			}
		}
	})
}

// UserPath reads the value Path of HKCU\Environment of the test, or "" when it holds none.
func (system) UserPath(t testing.TB) string {
	t.Helper()
	key, err := registry.OpenKey(registry.CURRENT_USER, "Environment", registry.QUERY_VALUE)
	if err != nil {
		t.Fatal(err)
	}
	defer key.Close()
	value, _, err := key.GetStringValue("Path")
	if err == registry.ErrNotExist {
		return ""
	}
	if err != nil {
		t.Fatal(err)
	}
	return value
}

// MakeUnreadable gives the folder at path a protected access list whose one entry gives the user of this process no right but to
// read and change the list, and which passes no entry on to what the folder holds. Windows does not check the
// search of the folders above a path (the right to bypass the traverse check), so an access to a path in the folder fails as
// denied for a file or folder that it holds and as missing for a name that it does not hold.
func (system) MakeUnreadable(path string) error { return setAccessList(path, "D:P(A;;RCWD;;;%[1]s)") }

// MakeUnwritable gives the folder at path a protected access list whose first entry denies the user of this process
// FILE_ADD_FILE and FILE_ADD_SUBDIRECTORY and whose second gives that user full access to the folder and to what it holds. The
// read-only attribute that os.Chmod sets on Windows stops no file from being created in a folder.
func (system) MakeUnwritable(path string) error {
	return setAccessList(path, "D:P(D;;0x6;;;%[1]s)(A;OICI;FA;;;%[1]s)")
}

// MakeAccessible gives the folder at path a protected access list that gives the user of this process alone full access to the
// folder and to what it holds.
func (system) MakeAccessible(path string) error { return setAccessList(path, "D:P(A;OICI;FA;;;%[1]s)") }

// DeniedReason is ERROR_ACCESS_DENIED.
func (system) DeniedReason() error { return sys.ERROR_ACCESS_DENIED }

// setAccessList sets on the file at path the protected access list of the security descriptor text, in which %[1]s names the
// user of this process; the entries that the list lets the folder pass on replace the inherited entries of what it holds.
func setAccessList(path, text string) error {
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return fmt.Errorf("the user of this process: %w", err)
	}
	descriptor, err := sys.SecurityDescriptorFromString(fmt.Sprintf(text, user.User.Sid.String()))
	if err != nil {
		return fmt.Errorf("the security descriptor %s: %w", text, err)
	}
	dacl, _, err := descriptor.DACL()
	if err != nil {
		return fmt.Errorf("the access list of %s: %w", text, err)
	}
	information := sys.SECURITY_INFORMATION(sys.DACL_SECURITY_INFORMATION | sys.PROTECTED_DACL_SECURITY_INFORMATION)
	if err := sys.SetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, information, nil, nil, dacl, nil); err != nil {
		return fmt.Errorf("set the access list of %s: %w", path, err)
	}
	return nil
}
