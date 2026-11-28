package workbench_test

import "testing"

// The first width row of the workspace page draws the description of its declared item (docs/spec/settings.md#controls).
func TestTheFirstWidthRowDrawsItsDeclaredDescription(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "workspace"})
	const description = "카드 안 사이드바와 저장된 크기가 없는 창 사이드바가 여는 크기."
	if !f.tester.HasText(description) {
		t.Fatalf("the first width row draws no description %q, texts %q", description, f.tester.Texts())
	}
}

// A minimum that is not below the maximum shows its line and no fix button (docs/spec/settings.md#layout-values).
func TestAMinimumThatIsNotBelowTheMaximumShowsItsLineWithoutAFixButton(t *testing.T) {
	h := acme()
	h.common["sidebarMinWidth"], h.common["sidebarMaxWidth"], h.common["sidebarWidth"] = 300.0, 300.0, 300.0
	f := newShell(t, h)
	f.run("core.settings.open", nil)
	f.runQuiet("core.settings-tab.nav", map[string]any{"page": "workspace"})
	if !f.tester.HasText("최소 폭(300pt)이 최대 폭(300pt)보다 작아야 한다.") {
		t.Fatalf("the minimum line is not drawn: %q", f.tester.Texts())
	}
	if f.has("core.settings-tab.fix", "") {
		t.Fatal("the minimum line draws a fix button, want none")
	}
}
