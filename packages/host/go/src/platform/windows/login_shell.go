//go:build windows

package windows

// The login shell of the user on Windows is the command interpreter that the variable ComSpec of the environment of the user names
// (docs/spec/cli.md#agents-in-the-application). Windows keeps no shell in the account of a user, as the user database of Unix
// does; the system sets ComSpec in the environment of every logon, and programs start the command interpreter through it.

import (
	"errors"
	"os"
	"path/filepath"
)

// LoginShell returns the value of ComSpec, which must be an absolute path.
func (implementation) LoginShell() (string, error) {
	shell := os.Getenv("ComSpec")
	if shell == "" {
		return "", errors.New("login shell: the environment names no ComSpec")
	}
	if !filepath.IsAbs(shell) {
		return "", errors.New("login shell: ComSpec " + shell + " is not an absolute path")
	}
	return shell, nil
}
