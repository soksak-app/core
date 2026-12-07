//go:build diagnostics

package host

import (
	"reflect"
	"testing"
)

// The function that SetLogPolicyWatchHook declares is the one that the watch of the policy file loads and calls with the paths it
// holds, and nil removes it, so the watch calls no function (docs/spec/logging.md#classes-and-policy).
// contract: log.policy.declared-watch-hook-receives-the-watched-paths
func TestTheDeclaredLogPolicyWatchHookIsTheFunctionThatTheWatchCalls(t *testing.T) {
	t.Cleanup(func() { SetLogPolicyWatchHook(nil) })
	var watched []string
	SetLogPolicyWatchHook(func(paths []string) { watched = append(watched, paths...) })
	hook := logPolicyWatchHook.Load()
	if hook == nil || *hook == nil {
		t.Fatal("the watch loads no function after the declaration")
	}
	(*hook)([]string{"/config/log-policy.json"})
	if !reflect.DeepEqual(watched, []string{"/config/log-policy.json"}) {
		t.Fatalf("the declared function received %v, want the path of the watch", watched)
	}
	SetLogPolicyWatchHook(nil)
	if hook := logPolicyWatchHook.Load(); hook == nil || *hook != nil {
		t.Fatal("the watch loads a function after nil removed it")
	}
}
