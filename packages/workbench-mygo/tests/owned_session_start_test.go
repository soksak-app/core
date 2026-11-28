// An owned session opens with a secret environment and deferred, and core.session.start starts a deferred session
// (docs/spec/plugins.md#owned-sessions, docs/spec/persistent-services.md#owned-session-messages). The owner's open message carries
// env and deferred only when the request gave them, and no record shows the value of env.
package workbench_test

import (
	"encoding/json"
	"strings"
	"testing"
)

// deferredShell is the window of sessionApplyShell, whose owner tab-owner opens the session s-1 with the reply of the open message.
func deferredShell(t *testing.T) (*tabShell, *ownedHost, *storedHost) {
	t.Helper()
	owned := &ownedHost{reply: func(op string, body map[string]any) map[string]any {
		if op == "open" {
			return map[string]any{"session": "s-1", "creation": body["session"].(map[string]any)["creation"]}
		}
		return map[string]any{"session": body["session"], "size": body["size"]}
	}}
	stored := &storedHost{installed: sessionPlugins, extra: owned.table(),
		projects: []map[string]any{gridProject(oneCard(tab("tab-owner", "term")))}}
	f := newTabShell(t, stored)
	f.open(t)
	return f, owned, stored
}

// runOn runs the command name for surface with params, settles the window, and returns the answer and the failure of the command.
func runOn(t *testing.T, f *tabShell, name, surface, params string) (any, error) {
	t.Helper()
	var value any
	var failure error
	answered := false
	f.shell.Registry().RunLaterOn(name, json.RawMessage(params), surface, func(result any, err error) { value, failure, answered = result, err, true })
	f.settle()
	if !answered {
		t.Fatalf("%s did not answer", name)
	}
	return value, failure
}

const (
	secretOpenParams   = `{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2},"env":[{"name":"TOKEN","value":"SECRET-VALUE"}],"deferred":true}`
	plainOpenParams    = `{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2}}`
	startParams        = `{"session":"s-1"}`
	secretValueMissing = "SECRET-VALUE"
)

func TestOpenSendsEnvAndDeferredInTheOpenMessage(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", secretOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	sends := owned.sent()
	equal(t, len(sends), 1)
	equal(t, sends[0].body["operation"], "open")
	equal(t, sends[0].body["env"], []any{map[string]any{"name": "TOKEN", "value": secretValueMissing}})
	equal(t, sends[0].body["deferred"], true)
}

func TestOpenSendsNoEnvOrDeferredMemberWhenTheRequestGivesNone(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", plainOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	body := owned.sent()[0].body
	if _, has := body["env"]; has {
		t.Fatalf("the open message carries env %v; want no env member", body["env"])
	}
	if _, has := body["deferred"]; has {
		t.Fatalf("the open message carries deferred %v; want no deferred member", body["deferred"])
	}
}

func TestOpenRefusesAnEnvValueThatIsNotAStringBeforeAnyRequest(t *testing.T) {
	f, owned, _ := deferredShell(t)
	_, err := runOn(t, f, "core.session.open", "tab-owner", `{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2},"env":[{"name":"TOKEN","value":7}]}`)
	if err == nil || err.Error() != "core.session.open env TOKEN value must be a string" {
		t.Fatalf("core.session.open error = %v, want the refusal that names TOKEN", err)
	}
	equal(t, len(owned.sent()), 0)
}

func TestStartSendsTheStartMessageOfADeferredSession(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", secretOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	before := len(owned.sent())
	value, err := runOn(t, f, "core.session.start", "tab-owner", startParams)
	if err != nil {
		t.Fatalf("core.session.start: %v", err)
	}
	equal(t, value, map[string]string{"session": "s-1"})
	sent := owned.sent()[before:]
	equal(t, len(sent), 1)
	equal(t, sent[0].surface, "tab-owner")
	equal(t, sent[0].body["operation"], "start")
	equal(t, sent[0].body["session"], "s-1")
}

func TestStartOfASessionThatWasNotOpenedDeferredIsRefused(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", plainOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	before := len(owned.sent())
	if _, err := runOn(t, f, "core.session.start", "tab-owner", startParams); err == nil || err.Error() != "session is not deferred" {
		t.Fatalf("core.session.start error = %v, want session is not deferred", err)
	}
	equal(t, len(owned.sent()), before)
}

func TestStartTwiceIsRefusedAfterTheFirstStart(t *testing.T) {
	f, _, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", secretOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	if _, err := runOn(t, f, "core.session.start", "tab-owner", startParams); err != nil {
		t.Fatalf("first core.session.start: %v", err)
	}
	if _, err := runOn(t, f, "core.session.start", "tab-owner", startParams); err == nil || err.Error() != "session already started" {
		t.Fatalf("second core.session.start error = %v, want session already started", err)
	}
}

func TestStartByAnotherSurfaceIsRefused(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.open", "tab-owner", secretOpenParams); err != nil {
		t.Fatalf("core.session.open: %v", err)
	}
	before := len(owned.sent())
	if _, err := runOn(t, f, "core.session.start", "tab-other", startParams); err == nil || err.Error() != "surface tab-other does not own session s-1" {
		t.Fatalf("core.session.start error = %v, want the owner refusal", err)
	}
	equal(t, len(owned.sent()), before)
}

func TestStartOfASessionThatIsNotOpenIsRefused(t *testing.T) {
	f, owned, _ := deferredShell(t)
	if _, err := runOn(t, f, "core.session.start", "tab-owner", startParams); err == nil || err.Error() != "session s-1 is not open" {
		t.Fatalf("core.session.start error = %v, want session s-1 is not open", err)
	}
	equal(t, len(owned.sent()), 0)
}

func TestSecretEnvValueIsAbsentFromEveryRecordOfTheWindow(t *testing.T) {
	f, _, stored := deferredShell(t)
	_, _ = runOn(t, f, "core.session.open", "tab-owner", secretOpenParams)
	f.settle()
	records, err := json.Marshal(stored.batches)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(records), secretValueMissing) {
		t.Fatalf("a log record of the window holds the secret value: %s", records)
	}
}
