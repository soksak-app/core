package workbench_test

import "testing"

// The look preview draws each sample line of its two cards with the text of the design: the terminal card shows its command line and its
// count line, the browser card its address and its status line (settings-36 11.html, miniPreview; docs/spec/settings.md#pages).
func TestTheLookPreviewDrawsTheSampleLinesOfTheDesign(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "look"})
	f.settle()
	for _, line := range []string{"~/project1 $ sok status", "● 3 cards · 2 agents", "localhost:5173", "200 GET /settings"} {
		if !f.tester.HasText(line) {
			t.Fatalf("the look preview has no sample line %q; the texts are %q", line, f.tester.Texts())
		}
	}
}
