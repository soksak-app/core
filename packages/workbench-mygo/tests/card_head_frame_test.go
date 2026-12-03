// The header of a card has the gap of 8 points and the side padding of 10 points of the design .card-h (docs/design/settings-projects-plugins.html).
package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestTheCardHeaderHasTheDesignGapAndPadding(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	if gap, ok := declared.Metric("card-head-gap"); !ok || gap != 8 {
		t.Fatalf("the chrome metric card-head-gap is %v (declared %v), want 8", gap, ok)
	}
	if pad, ok := declared.Metric("card-head-pad"); !ok || pad != 10 {
		t.Fatalf("the chrome metric card-head-pad is %v (declared %v), want 10", pad, ok)
	}
}
