// A command registered on the surface of its caller checks its parameters before it runs, as a command of the page does: an unknown
// member and a missing required member are refused with the texts of the page (docs/spec/exposure.md#command-parameters).
package workbench_test

import "testing"

func TestASurfaceCommandRefusesAnUnknownMemberWithTheTextOfThePage(t *testing.T) {
	f, owned, _ := deferredShell(t)
	_, err := runOn(t, f, "core.session.open", "tab-owner", `{"plugin":"term","params":{},"size":{"width":640,"height":384,"scale":2},"bogus":1}`)
	if err == nil || err.Error() != "command core.session.open: unknown parameter bogus" {
		t.Fatalf("core.session.open error = %v, want command core.session.open: unknown parameter bogus", err)
	}
	equal(t, len(owned.sent()), 0)
}

func TestASurfaceCommandRefusesAMissingRequiredMemberWithTheTextOfThePage(t *testing.T) {
	f, owned, _ := deferredShell(t)
	_, err := runOn(t, f, "core.session.end", "tab-owner", `{}`)
	if err == nil || err.Error() != "command core.session.end: parameter session is required" {
		t.Fatalf("core.session.end error = %v, want command core.session.end: parameter session is required", err)
	}
	equal(t, len(owned.sent()), 0)
}
