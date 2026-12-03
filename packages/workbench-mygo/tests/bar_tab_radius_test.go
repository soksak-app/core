// A project tab of the bar has the corner radius 5 points of the design (docs/design/settings-projects-plugins.html, .ptab), declared as bar-tab-radius.
package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestTheBarTabDeclaresItsRadius(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	if radius, ok := declared.Metric("bar-tab-radius"); !ok || radius != 5 {
		t.Fatalf("the chrome metric bar-tab-radius is %v (declared %v), want 5", radius, ok)
	}
}
