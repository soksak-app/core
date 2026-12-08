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
