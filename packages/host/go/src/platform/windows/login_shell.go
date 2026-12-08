//go:build windows

package windows

// The login shell of the user on Windows is the command interpreter that the variable ComSpec of the environment of the user names
// (docs/spec/cli.md#agents-in-the-application). Windows keeps no shell in the account of a user, as the user database of Unix
// does; the system sets ComSpec in the environment of every logon, and programs start the command interpreter through it.
//
// No start file of that interpreter sets the environment of the user: the system builds the environment of a logon from the
// variables of the system (HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment) and of the user (HKCU\Environment),
// expanded, which CreateEnvironmentBlock returns for the token of the user. LogonEnvironment returns that block.

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"unsafe"

	"golang.org/x/sys/windows"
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

// LogonEnvironment returns the environment block that a new logon of the user of this process gets, built by
// CreateEnvironmentBlock from the token of the process without the environment of this process.
func (implementation) LogonEnvironment() (_ []string, _ bool, err error) {
	var token windows.Token
	if err := windows.OpenProcessToken(windows.CurrentProcess(), windows.TOKEN_QUERY|windows.TOKEN_DUPLICATE|windows.TOKEN_IMPERSONATE,
		&token); err != nil {
		return nil, false, fmt.Errorf("logon environment: open the process token: %w", err)
	}
	defer func() {
		if closeErr := token.Close(); closeErr != nil {
			err = errors.Join(err, fmt.Errorf("logon environment: close the process token: %w", closeErr))
		}
	}()
	var block *uint16
	if err := windows.CreateEnvironmentBlock(&block, token, false); err != nil {
		return nil, false, fmt.Errorf("logon environment: CreateEnvironmentBlock: %w", err)
	}
	environment := environmentEntries(block)
	if err := windows.DestroyEnvironmentBlock(block); err != nil {
		return nil, false, fmt.Errorf("logon environment: DestroyEnvironmentBlock: %w", err)
	}
	return environment, true, nil
}

// environmentEntries reads an environment block: strings of `NAME=value` that each end with a null character, and a null
// character after the last.
func environmentEntries(block *uint16) []string {
	var entries []string
	at := unsafe.Pointer(block)
	for {
		length := 0
		for *(*uint16)(unsafe.Add(at, length*2)) != 0 {
			length++
		}
		if length == 0 {
			return entries
		}
		entries = append(entries, windows.UTF16ToString(unsafe.Slice((*uint16)(at), length)))
		at = unsafe.Add(at, (length+1)*2)
	}
}
