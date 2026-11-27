package workbench

import "testing"

// A slider drag snaps to the step of its row: the sidebar size rows move in steps of 10 points (docs/spec/settings.md#controls).
func TestASliderValueSnapsToItsStep(t *testing.T) {
	cases := []struct{ value, step, want float64 }{
		{73, 10, 70},
		{76, 10, 80},
		{5, 1, 5},
	}
	for _, c := range cases {
		if got := snapStep(c.value, c.step); got != c.want {
			t.Errorf("snapStep(%v, %v) = %v, want %v", c.value, c.step, got, c.want)
		}
	}
}
