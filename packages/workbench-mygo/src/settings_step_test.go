package workbench

import (
	"encoding/json"
	"testing"
)

// A Number or a Slider moves by its declared step, and by 1 when it declares none. A declared step that is not a positive integer is
// refused (docs/spec/settings.md#declarations).
func TestDeclaredStepOfAnItemIsItsStepOrOne(t *testing.T) {
	var declared, absent, zero DeclaredItem
	if err := json.Unmarshal([]byte(`{"component":"Number","key":"k","step":2}`), &declared); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal([]byte(`{"component":"Number","key":"k"}`), &absent); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal([]byte(`{"component":"Slider","key":"k","step":0}`), &zero); err != nil {
		t.Fatal(err)
	}
	if got, err := declared.stepValue("k"); err != nil || got != 2 {
		t.Fatalf("a declared step of 2 reads as %d, %v", got, err)
	}
	if got, err := absent.stepValue("k"); err != nil || got != 1 {
		t.Fatalf("an item without a declared step reads as %d, %v; want 1", got, err)
	}
	if _, err := zero.stepValue("k"); err == nil || err.Error() != "the Slider k declares the step 0, which is not a positive integer" {
		t.Fatalf("a declared step of 0 gives %v", err)
	}
}

// The minus and the plus of a stepper set the value one step lower or higher, and stop at the bounds.
func TestStepperTargetsMoveByTheStepWithinTheBounds(t *testing.T) {
	cases := []struct{ value, step, lo, hi, down, up float64 }{
		{5, 2, 1, 10, 3, 7},
		{2, 2, 1, 10, 1, 4},
		{9, 2, 1, 10, 7, 10},
	}
	for _, c := range cases {
		if down, up := stepperTargets(c.value, c.step, c.lo, c.hi); down != c.down || up != c.up {
			t.Fatalf("value %v step %v in %v..%v gives down %v up %v; want %v and %v", c.value, c.step, c.lo, c.hi, down, up, c.down, c.up)
		}
	}
}
