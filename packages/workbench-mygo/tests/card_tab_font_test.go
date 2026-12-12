// A tab of a card header draws its name in the font of card-tab-font at 11.5 points at the base text size: sans-system since F2177, as the
// room design v19 draws .tab (it replaces the mono font of F1217-18-11-3, whose name this test keeps).
package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestTheCardTabDeclaresItsMonoFontAndSize(t *testing.T) {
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
