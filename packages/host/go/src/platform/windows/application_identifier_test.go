//go:build windows

package windows

import (
	"fmt"
	"strings"
	"testing"
	"unsafe"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

var procGetCurrentProcessExplicitAppUserModelID = sys.NewLazySystemDLL("shell32.dll").NewProc("GetCurrentProcessExplicitAppUserModelID")

// contract: platform.windows.application-identifier.app-user-model-id
func TestAnIdentifierIsOneTo128CharactersWithoutASpace(t *testing.T) {
	for _, valid := range []string{"app.soksak.wails", strings.Repeat("a", 128)} {
		if err := checkApplicationIdentifier(valid); err != nil {
			t.Fatalf("identifier %q: %v", valid, err)
		}
	}
	for _, invalid := range []string{"", "app soksak", "app\tsoksak", strings.Repeat("a", 129)} {
		want := fmt.Sprintf("application identifier %q is not 1 to 128 characters without a space or a control character", invalid)
		if err := checkApplicationIdentifier(invalid); err == nil || err.Error() != want {
			t.Fatalf("identifier %q: error %v, want %q", invalid, err, want)
		}
	}
}

// contract: platform.windows.application-identifier.app-user-model-id
func TestTheRegistrationNamesTheApplicationForTheToastsOfTheCurrentUser(t *testing.T) {
	const identifier = "app.soksak.test.identifier.go"
	path := applicationRegistrationKey(identifier)
	if path != `Software\Classes\AppUserModelId\app.soksak.test.identifier.go` {
		t.Fatalf("key %q", path)
	}
	if err := registerApplication(identifier); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := registry.DeleteKey(registry.CURRENT_USER, path); err != nil {
			t.Errorf("remove the test registration: %v", err)
		}
	})
	key, err := registry.OpenKey(registry.CURRENT_USER, path, registry.QUERY_VALUE)
	if err != nil {
		t.Fatal(err)
	}
	defer key.Close()
	name, _, err := key.GetStringValue("DisplayName")
	if err != nil || name != applicationDisplayName {
		t.Fatalf("display name %q, error %v", name, err)
	}
}

// contract: platform.windows.application-identifier.app-user-model-id
func TestTheIdentifierIsTheAppUserModelIDOfTheProcessOnce(t *testing.T) {
	const identifier = "app.soksak.test.process.go"
	t.Cleanup(func() {
		if err := registry.DeleteKey(registry.CURRENT_USER, applicationRegistrationKey(identifier)); err != nil {
			t.Errorf("remove the test registration: %v", err)
		}
	})
	if err := (implementation{}).SetApplicationIdentifier(identifier); err != nil {
		t.Fatal(err)
	}
	var text *uint16
	if result, _, _ := procGetCurrentProcessExplicitAppUserModelID.Call(uintptr(unsafe.Pointer(&text))); failedResult(result) {
		t.Fatal(resultError("GetCurrentProcessExplicitAppUserModelID", result))
	}
	current := sys.UTF16PtrToString(text)
	sys.CoTaskMemFree(unsafe.Pointer(text))
	if current != identifier {
		t.Fatalf("AppUserModelID %q, want %q", current, identifier)
	}
	if err := (implementation{}).SetApplicationIdentifier(identifier); err != nil {
		t.Fatalf("the same identifier again: %v", err)
	}
	want := `the application identifier is "app.soksak.test.process.go" and cannot become "app.soksak.other"`
	if err := (implementation{}).SetApplicationIdentifier("app.soksak.other"); err == nil || err.Error() != want {
		t.Fatalf("another identifier: error %v, want %q", err, want)
	}
	if got, err := currentApplicationIdentifier("the jump list"); err != nil || got != identifier {
		t.Fatalf("current identifier %q, error %v", got, err)
	}
}
