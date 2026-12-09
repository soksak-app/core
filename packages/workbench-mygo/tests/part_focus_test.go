// The shared case of the one focus of a generated part (docs/spec/cases/part-focus.json, docs/spec/host-parity.md#components-from-one-spec).
// The generator writes the page rules from the same file and the gpuikit workbench runs it, so the three hosts read one edge, one ring
// and one width.
package workbench_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// contract: components.part-focus-is-the-focus-of-a-settings-field
func TestTheFocusOfAPartIsTheSharedCase(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "part-focus.json"))
	if err != nil {
		t.Fatal(err)
	}
	var focus struct {
		Edge, EdgeWidth, Ring, Width string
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
	got := workbench.PartFocus(palette, declared)
	if got.Edge != token(focus.Edge) {
		t.Errorf("the edge is %v, not the token %s %v", got.Edge, focus.Edge, token(focus.Edge))
	}
	// The line width of the theme is the token bw, which the palette holds as its border width.
	if focus.EdgeWidth != "bw" || got.EdgeWidth != palette.BorderWidth {
		t.Errorf("the edge is %v wide, not the line width %s %v", got.EdgeWidth, focus.EdgeWidth, palette.BorderWidth)
	}
	if got.Ring != token(focus.Ring) {
		t.Errorf("the ring is %v, not the token %s %v", got.Ring, focus.Ring, token(focus.Ring))
	}
	if want := float32(declared.ChromeNumber(focus.Width, "px")); got.Width != want {
		t.Errorf("the ring is %v wide, not %s %v", got.Width, focus.Width, want)
	}
}
