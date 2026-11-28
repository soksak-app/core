// A session that its open deferred and that the service holds unstarted stays held after a restart, and its start is sent once; the
// sessions answer that lacks the deferred or started flag is refused before any session is adopted (docs/spec/persistent-services.md#owned-sessions).
package workbench_test

import "testing"

// restoredEntry is an entry of the sessions answer of the service for the session session of plugin terminal owned by surface.
func restoredEntry(session, surface string, deferred, started any) map[string]any {
	entry := map[string]any{"session": session, "surface": surface, "root": "/work", "creation": "c-" + session,
		"size": map[string]any{"width": 640, "height": 384, "scale": 2}, "plugin": "terminal", "program": nil, "params": map[string]any{}}
	if deferred != nil {
		entry["deferred"] = deferred
	}
	if started != nil {
		entry["started"] = started
	}
	return entry
}

// adoptFixture adopts the sessions of the fixture's service, with kept-tab live.
func adoptFixture(t *testing.T, f *ownedFixture, entries ...map[string]any) error {
	t.Helper()
	f.host.sessions = entries
	f.host.reply = func(op string, body map[string]any) map[string]any {
		return map[string]any{"session": body["session"]}
	}
	var adopted error
	answered := false
	f.sessions.Adopt(func(surface string) bool { return surface == "kept-tab" }, func(err error) { adopted, answered = err, true })
	f.pending.drain(t)
	if !answered {
		t.Fatal("adopt did not answer")
	}
	return adopted
}

func TestAdoptionKeepsAHeldDeferredSessionUntilItsStart(t *testing.T) {
	f := newOwnedFixture(t)
	if err := adoptFixture(t, f, restoredEntry("s-6", "kept-tab", true, false)); err != nil {
		t.Fatalf("adopt = %v", err)
	}
	f.host.mu.Lock()
	f.host.sends = nil
	f.host.mu.Unlock()
	if err := f.run(func(answer func(error)) { f.sessions.Start("kept-tab", "s-6", answer) }); err != nil {
		t.Fatalf("start of the held session = %v, want it started", err)
	}
	sends := f.host.sent()
	equal(t, len(sends), 1)
	equal(t, sends[0].surface, "kept-tab")
	equal(t, sends[0].body, map[string]any{"operation": "start", "session": "s-6"})
}

func TestAdoptionRefusesASecondStartOfAStartedDeferredSession(t *testing.T) {
	f := newOwnedFixture(t)
	if err := adoptFixture(t, f, restoredEntry("s-7", "kept-tab", true, true)); err != nil {
		t.Fatalf("adopt = %v", err)
	}
	if err := f.run(func(answer func(error)) { f.sessions.Start("kept-tab", "s-7", answer) }); err == nil || err.Error() != "session already started" {
		t.Fatalf("start of a started session = %v, want session already started", err)
	}
	equal(t, len(f.host.sent()), 0)
}

func TestAdoptionRefusesAnEntryWithoutTheDeferredFlagBeforeAnySession(t *testing.T) {
	f := newOwnedFixture(t)
	err := adoptFixture(t, f, restoredEntry("s-8", "kept-tab", nil, false))
	if err == nil || err.Error() != "invalid message: sessions deferred is not a boolean" {
		t.Fatalf("adopt = %v, want invalid message: sessions deferred is not a boolean", err)
	}
	equal(t, len(f.sessions.Status()), 0)
	equal(t, len(f.host.sent()), 0)
}
