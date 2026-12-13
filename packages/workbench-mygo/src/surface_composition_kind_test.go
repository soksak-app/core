package workbench

import (
	"encoding/json"
	"testing"
)

// core.surfaces reports the kind of the composition that the section of a surface declares, so a section that the window draws from a
// spec is no view (docs/spec/exposure.md#plugin-processes).
// contract: surfaces.spec-row
func TestASectionSurfaceHasTheKindOfItsComposition(t *testing.T) {
	for composition, want := range map[string]string{
		`{"kind": "spec", "ui": "members"}`:     "spec",
		`{"kind": "view", "page": "ui/s.html"}`: "view",
	} {
		held := &heldSurface{composition: json.RawMessage(composition), section: &sectionStart{}}
		if kind, err := held.compositionKind(); err != nil || kind != want {
			t.Errorf("the section of %s has the kind %q (%v), want %q", composition, kind, err, want)
		}
	}
}
