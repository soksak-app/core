// The shared case of the one focus of a field of the settings (docs/spec/cases/settings-focus.json, docs/spec/settings.md#controls).
// The page and the gpuikit workbench run the same file, so the three hosts read one edge, one ring and one width.
package workbench_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestTheFocusOfASettingsFieldIsTheSharedCase(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "settings-focus.json"))
	if err != nil {
		t.Fatal(err)
	}
	var focus struct {
		Edge, Ring, Width string
	}
	if err := json.Unmarshal(text, &focus); err != nil {
		t.Fatal(err)
	}
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	// The default palette is the dark mode of the first theme of the declaration.
	themes := declaredThemes(t)
	token := func(name string) ui.Color { return ui.Hex(themes[0]["dark"].(map[string]any)[name].(string)) }
	got := workbench.FieldFocus(palette, declared)
	if got.Edge != token(focus.Edge) {
		t.Errorf("the edge is %v, not the token %s %v", got.Edge, focus.Edge, token(focus.Edge))
	}
	if got.Ring != token(focus.Ring) {
		t.Errorf("the ring is %v, not the token %s %v", got.Ring, focus.Ring, token(focus.Ring))
	}
	if want := float32(declared.ChromeNumber(focus.Width, "px")); got.Width != want {
		t.Errorf("the width is %v, not %s %v", got.Width, focus.Width, want)
	}
}
