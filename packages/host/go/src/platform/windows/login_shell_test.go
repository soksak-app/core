//go:build windows

package windows

import (
	"errors"
	"fmt"
	"os"
	"slices"
	"strings"
	"testing"

	"golang.org/x/sys/windows/registry"
)

// contract: platform.windows.login-shell.logon-environment-holds-the-user-variables
func TestTheLogonEnvironmentHoldsTheVariablesOfTheUser(t *testing.T) {
	key, err := registry.OpenKey(registry.CURRENT_USER, "Environment", registry.QUERY_VALUE|registry.SET_VALUE)
	if err != nil {
		t.Fatal(err)
	}
	// The cleanups run in reverse order, so the key closes after the removal of the variable.
	t.Cleanup(func() {
		if err := key.Close(); err != nil {
			t.Errorf("close the key: %v", err)
		}
	})
	// The variable of the user is set for the test only, as a value that the logon expands, and removed after it. It refers to
	// USERPROFILE, which CreateEnvironmentBlock sets from the profile of the token before it expands the variables of the user;
	// it sets USERNAME after them, so a reference to USERNAME expands to the name of the system environment.
	name := fmt.Sprintf("SOKSAK_TEST_LOGON_%d", os.Getpid())
	if err := key.SetExpandStringValue(name, "%USERPROFILE%-logon"); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := key.DeleteValue(name); err != nil {
			t.Errorf("remove %s: %v", name, err)
		}
	})
	environment, held, err := (implementation{}).LogonEnvironment()
	if err != nil {
		t.Fatal(err)
	}
	if !held {
		t.Fatal("Windows holds the environment of a logon, and the operation answered that it does not")
	}
	values := map[string]string{}
	for _, entry := range environment {
		// The names of Windows variables do not distinguish case.
		if variable, value, found := strings.Cut(entry, "="); found {
			values[strings.ToUpper(variable)] = value
		}
	}
	// The block belongs to the user of the token: its USERNAME and USERPROFILE are those of this process.
	for _, variable := range []string{"USERNAME", "USERPROFILE"} {
		if values[variable] != os.Getenv(variable) {
			t.Errorf("the logon environment holds %s=%q, want %q", variable, values[variable], os.Getenv(variable))
		}
	}
	if want := os.Getenv("USERPROFILE") + "-logon"; values[strings.ToUpper(name)] != want {
		t.Fatalf("the logon environment holds %s=%q, want %q", name, values[strings.ToUpper(name)], want)
	}
	userPath, _, err := key.GetStringValue("Path")
	if errors.Is(err, registry.ErrNotExist) {
		// default: a user without a Path of its own adds no folder to the PATH of the logon.
		userPath = ""
	} else if err != nil {
		t.Fatal(err)
	}
	expanded, err := registry.ExpandString(userPath)
	if err != nil {
		t.Fatal(err)
	}
	logonPath := strings.Split(strings.ToLower(values["PATH"]), ";")
	for _, folder := range strings.Split(strings.ToLower(expanded), ";") {
		if folder != "" && !slices.Contains(logonPath, folder) {
			t.Errorf("the PATH of the logon %q lacks the folder %q of the user", values["PATH"], folder)
		}
	}
	if values["PATH"] == "" {
		t.Error("the logon environment holds no PATH")
	}
}

// contract: platform.windows.login-shell.is-the-command-interpreter
func TestTheLoginShellIsTheCommandInterpreterOfTheUser(t *testing.T) {
	shell, err := (implementation{}).LoginShell()
	if err != nil {
		t.Fatal(err)
	}
	if shell != os.Getenv("ComSpec") {
		t.Fatalf("the login shell is %q, want ComSpec %q", shell, os.Getenv("ComSpec"))
	}
	if info, err := os.Stat(shell); err != nil || info.IsDir() {
		t.Fatalf("the login shell %q is no file: %v", shell, err)
	}
}
