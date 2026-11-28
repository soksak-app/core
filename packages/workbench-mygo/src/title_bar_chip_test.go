package workbench

import "testing"

// The settings chip label is set in the declared mono face, the design .tchip font (font 12px var(--mono)).
func TestTheSettingsChipLabelAsksForTheMonoFace(t *testing.T) {
	const mono = `ui-monospace,"SF Mono",Menlo,monospace`
	if got := settingsChipFont(mono); got != mono {
		t.Fatalf("the chip label font is %q, want the declared mono face %q", got, mono)
	}
}
