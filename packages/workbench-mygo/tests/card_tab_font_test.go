// A tab of a card header draws its name in the system UI font at 11.5 points at the base text size, as the design .tab of the room board
// (Main.dc.html) sets the UI font, so the Hangul of a tab name is not spaced as in a mono font.
package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestTheCardTabDeclaresItsUIFontAndSize(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	if size, ok := declared.Metric("card-tab-at-base"); !ok || size != 11.5 {
		t.Fatalf("the chrome metric card-tab-at-base is %v (declared %v), want 11.5", size, ok)
	}
	if font := declared.ChromeValue("card-tab-font"); font != "sans-system" {
		t.Fatalf("the card tab font is %q, want the font id sans-system", font)
	}
}
