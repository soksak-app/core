//go:build windows

package windows

// The home of an agent environment and the user PATH registration of Windows (docs/spec/cli.md#user-path-registration). The
// registration writes the value Path of HKCU\Environment, so each check maps HKEY_CURRENT_USER of this process to a key of its own
// (RegOverridePredefKey) and the variable of the person stays unchanged.

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	sys "golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// regOverridePredefKey is RegOverridePredefKey of advapi32, which x/sys/windows does not declare.
var regOverridePredefKey = sys.NewLazySystemDLL("advapi32.dll").NewProc("RegOverridePredefKey")

// currentUser is HKEY_CURRENT_USER as a handle of the process, the value 0x80000001 of a LONG extended to the width of a handle;
// RegOverridePredefKey takes only that form.
const currentUser = ^uintptr(0x7FFFFFFE)

// overridePredefinedKey maps HKEY_CURRENT_USER of this process to key, or back to the key of the user for key 0.
func overridePredefinedKey(key sys.Handle) error {
	if code, _, _ := regOverridePredefKey.Call(currentUser, uintptr(key)); code != 0 {
		return fmt.Errorf("RegOverridePredefKey: %w", sys.Errno(code))
	}
	return nil
}

// isolatedUserKey maps HKEY_CURRENT_USER of this process to a new key under the key of the user for the check, with an
// Environment key whose value Path is path of the type kind (registry.EXPAND_SZ or registry.SZ), or no value for kind 0, and
// removes the key at the end of the check.
func isolatedUserKey(t *testing.T, path string, kind uint32) {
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
	switch kind {
	case registry.EXPAND_SZ:
		err = environment.SetExpandStringValue("Path", path)
	case registry.SZ:
		err = environment.SetStringValue("Path", path)
	}
	if closeErr := environment.Close(); err == nil {
		err = closeErr
	}
	if err != nil {
		t.Fatal(err)
	}
	if err := overridePredefinedKey(sys.Handle(key)); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := overridePredefinedKey(0); err != nil {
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

// userPath reads the value Path of the isolated key and its type.
func userPath(t *testing.T) (string, uint32) {
	t.Helper()
	key, err := registry.OpenKey(registry.CURRENT_USER, "Environment", registry.QUERY_VALUE)
	if err != nil {
		t.Fatal(err)
	}
	defer key.Close()
	value, kind, err := key.GetStringValue("Path")
	if err != nil {
		t.Fatal(err)
	}
	return value, kind
}

// applicationSok copies this test program to a sok.exe in the folder of an application in home and returns its path.
func applicationSok(t *testing.T, home string) string {
	t.Helper()
	self, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(self)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(home, "Programs", "soksak", "sok.exe")
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, data, 0o755); err != nil {
		t.Fatal(err)
	}
	return path
}

// The home of the environment of an agent on Windows is USERPROFILE, which claude takes as the home; HOME is no variable of
// Windows (docs/spec/cli.md#operating-systems).
// contract: cli.setup.environment-prints-the-variables
func TestTheHomeOfTheAgentEnvironmentIsTheUserProfile(t *testing.T) {
	profile := t.TempDir()
	t.Setenv("USERPROFILE", profile)
	t.Setenv("HOME", `C:\elsewhere`)
	environment, err := sok.ProcessAgentEnvironment()
	if err != nil {
		t.Fatal(err)
	}
	if environment.Home == nil {
		t.Fatalf("the agent environment has no home, want %s", profile)
	}
	if *environment.Home != profile {
		t.Fatalf("the home of the agent environment is %s, want %s", *environment.Home, profile)
	}
	line, err := json.Marshal(environment)
	if err != nil {
		t.Fatal(err)
	}
	var fields map[string]any
	if err := json.Unmarshal(line, &fields); err != nil || fields["HOME"] != profile {
		t.Fatalf("the line %s holds no HOME %s: %v", line, profile, err)
	}
}

// contract: cli.setup.windows-user-path-is-the-user-variable
func TestTheUserPathRegistrationIsTheFolderOfSokInTheUserVariable(t *testing.T) {
	existing := `%USERPROFILE%\bin;C:\tools`
	isolatedUserKey(t, existing, registry.EXPAND_SZ)
	home := t.TempDir()
	executable := applicationSok(t, home)
	folder := filepath.Dir(executable)
	paths := `C:\Windows\system32`
	environment := sok.AgentEnvironment{Home: &home, Path: &paths, Variables: map[string]string{}}
	record := filepath.Join(home, "AppData", "Roaming", "app.soksak", "agent-setup.json")

	if part, err := sok.UserPathState(environment); err != nil || part.Enabled == nil || !*part.Enabled || part.State != "missing" {
		t.Fatalf("state before the registration: %+v, %v", part, err)
	}
	if changed, err := sok.ConfigureUserPath(environment, `C:\Windows\system32\cmd.exe`, executable, nil); err != nil || !changed {
		t.Fatalf("the registration: changed %v, %v", changed, err)
	}
	if value, kind := userPath(t); value != existing+";"+folder || kind != registry.EXPAND_SZ {
		t.Fatalf("the user Path is %q of type %d, want %q of type %d", value, kind, existing+";"+folder, registry.EXPAND_SZ)
	}
	var written struct {
		Format int `json:"format"`
		Path   struct {
			Enabled  *bool    `json:"enabled"`
			Profiles []string `json:"profiles"`
			Entries  []string `json:"entries"`
		} `json:"path"`
	}
	data, err := os.ReadFile(record)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, &written); err != nil || written.Format != 1 || written.Path.Enabled == nil || !*written.Path.Enabled ||
		written.Path.Profiles == nil || len(written.Path.Profiles) != 0 || !slices.Equal(written.Path.Entries, []string{folder}) {
		t.Fatalf("the record is %s: %v", data, err)
	}
	// A fresh environment of a logon finds the sok of the folder, and the registration is current.
	fresh := paths + ";" + folder
	environment.Path = &fresh
	if part, err := sok.UserPathState(environment); err != nil || part.State != "ok" || part.File != executable {
		t.Fatalf("state after the registration: %+v, %v", part, err)
	}
	if changed, err := sok.ConfigureUserPath(environment, `C:\Windows\system32\cmd.exe`, executable, nil); err != nil || changed {
		t.Fatalf("a current registration changed: %v, %v", changed, err)
	}
	disabled := false
	if changed, err := sok.ConfigureUserPath(environment, `C:\Windows\system32\cmd.exe`, executable, &disabled); err != nil || !changed {
		t.Fatalf("the disable: changed %v, %v", changed, err)
	}
	if value, kind := userPath(t); value != existing || kind != registry.EXPAND_SZ {
		t.Fatalf("the user Path after the disable is %q of type %d, want %q", value, kind, existing)
	}
	environment.Path = &paths
	if changed, err := sok.ConfigureUserPath(environment, `C:\Windows\system32\cmd.exe`, executable, nil); err != nil || changed {
		t.Fatalf("a disabled registration changed at a start: %v, %v", changed, err)
	}
	if part, err := sok.UserPathState(environment); err != nil || part.Enabled == nil || *part.Enabled || part.State != "ok" {
		t.Fatalf("state of the disabled registration: %+v, %v", part, err)
	}
}

// A user without the value Path gets one of the type REG_EXPAND_SZ that holds the folder.
// contract: cli.setup.windows-user-path-is-the-user-variable
func TestTheUserPathRegistrationCreatesAnAbsentUserVariable(t *testing.T) {
	isolatedUserKey(t, "", 0)
	home := t.TempDir()
	executable := applicationSok(t, home)
	paths := `C:\Windows\system32`
	environment := sok.AgentEnvironment{Home: &home, Path: &paths, Variables: map[string]string{}}
	if changed, err := sok.ConfigureUserPath(environment, `C:\Windows\system32\cmd.exe`, executable, nil); err != nil || !changed {
		t.Fatalf("the registration: changed %v, %v", changed, err)
	}
	if value, kind := userPath(t); value != filepath.Dir(executable) || kind != registry.EXPAND_SZ {
		t.Fatalf("the user Path is %q of type %d", value, kind)
	}
}

// The user configuration folder of the record is APPDATA of the environment when it is absolute, else AppData\Roaming of the home,
// and the home of the person is a folder of the user of the process.
// contract: cli.setup.windows-user-path-is-the-user-variable
func TestTheUserConfigFolderIsTheRoamingFolderOfTheEnvironment(t *testing.T) {
	home := t.TempDir()
	system := selectedPlatform(t)
	for variables, want := range map[string]string{
		`C:\roaming`: `C:\roaming`,
		"roaming":    filepath.Join(home, "AppData", "Roaming"),
		"":           filepath.Join(home, "AppData", "Roaming"),
	} {
		got, err := system.UserConfigFolder(home, map[string]string{"APPDATA": variables})
		if err != nil || got != want {
			t.Errorf("the user configuration folder of APPDATA %q is %q, %v, want %q", variables, got, err, want)
		}
	}
	if owned, err := system.OwnsFolder(home); err != nil || !owned {
		t.Fatalf("the folder of the check is not owned by its user: %v, %v", owned, err)
	}
	if err := system.UserPath(); err != nil {
		t.Fatalf("the user PATH registration is %v", err)
	}
	if err := system.RegisteredSok(applicationSok(t, home)); err != nil {
		t.Fatalf("the sok of an application folder is refused: %v", err)
	}
}
