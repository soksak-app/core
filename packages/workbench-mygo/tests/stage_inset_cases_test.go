// The shared cases of the inset of the stage (docs/spec/cases/stage-inset.json, docs/spec/settings.md#values) run against the shell of
// the mygo workbench: each case starts a shell whose host stores the common settings of the case, opens a project, and measures the
// element core.plane that the shell draws inside the stage, which spans the window of 1200 points while the project tabs stand at the top.
package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

// contract: settings.look.stage-inset
func TestEachSharedStageInsetCaseGivesTheInsetOfTheDrawnPlane(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "stage-inset.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Description string `json:"description"`
		Cases       []struct {
			Name     string         `json:"name"`
			Settings map[string]any `json:"settings"`
			Inset    float64        `json:"inset"`
		} `json:"cases"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("stage-inset.json: %v", err)
	}
	for _, c := range file.Cases {
		t.Run(c.Name, func(t *testing.T) {
			f := newShell(t, &storedHost{common: c.Settings})
			f.run("core.home.open-path", map[string]string{"path": "/work/alpha"})
			plane := f.box("core.plane", "")
			left, right := float64(plane.X), 1200-float64(plane.X+plane.W)
			if left != c.Inset || right != c.Inset {
				t.Fatalf("the plane %+v stands %v from the left edge of the stage and %v from its right edge, want %v", plane, left, right, c.Inset)
			}
		})
	}
}
