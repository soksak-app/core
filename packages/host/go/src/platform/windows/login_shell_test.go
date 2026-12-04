//go:build windows

package windows

import (
	"os"
	"testing"
)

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
