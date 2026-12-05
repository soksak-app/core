//go:build diagnostics

package host

import "testing"

// The function that SetProcessLockHook declares is the one that the acquisition of the process lock loads and calls with the
// configuration directory of the lock, and nil removes it, so the acquisition calls no function (docs/spec/endpoint.md#discovery).
// contract: endpoint.lock.declared-hook-receives-the-directory
func TestTheDeclaredProcessLockHookIsTheFunctionThatTheAcquisitionCalls(t *testing.T) {
	t.Cleanup(func() { SetProcessLockHook(nil) })
	var directories []string
	SetProcessLockHook(func(directory string) { directories = append(directories, directory) })
	hook := processLockHook.Load()
	if hook == nil || *hook == nil {
		t.Fatal("the acquisition loads no function after the declaration")
	}
	(*hook)("/config")
	if len(directories) != 1 || directories[0] != "/config" {
		t.Fatalf("the declared function received %v, want the configuration directory", directories)
	}
	SetProcessLockHook(nil)
	if hook := processLockHook.Load(); hook == nil || *hook != nil {
		t.Fatal("the acquisition loads a function after nil removed it")
	}
}
