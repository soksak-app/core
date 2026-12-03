package workbench

import (
	"testing"
)

// The title bar spaces its items by the design gap of .tb, 10px (docs/design/settings-projects-plugins.html), which the declaration names title-bar-gap.
func TestTheTitleBarSpacesItemsByTheDesignGap(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	m, err := readMetrics(declared)
	if err != nil {
		t.Fatal(err)
	}
	if m.titleGap != 10 {
		t.Fatalf("the title bar gap = %v, want the design gap 10", m.titleGap)
	}
}
