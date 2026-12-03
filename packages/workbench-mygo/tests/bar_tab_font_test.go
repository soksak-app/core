// A project tab of the bar draws its name in the mono font at 11.5 points at the base text size (docs/design/settings-projects-plugins.html, .ptab).
package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestTheBarTabDeclaresItsMonoFontAndSize(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	if size, ok := declared.Metric("bar-tab-at-base"); !ok || size != 11.5 {
		t.Fatalf("the chrome metric bar-tab-at-base is %v (declared %v), want 11.5", size, ok)
	}
	if font := declared.ChromeValue("bar-tab-font"); font != "mono-system" {
		t.Fatalf("the bar tab font is %q, want the font id mono-system", font)
	}
}
