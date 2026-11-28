package workbench

import (
	"encoding/json"
	"testing"
)

// A row moves its stepper by its declared step, and by 1 when it declares none. A declared step that is not a positive integer is refused
// (docs/spec/settings.md#declarations).
func TestDeclaredStepOfARowIsItsStepOrOne(t *testing.T) {
	var declared, absent, zero declaredRow
	if err := json.Unmarshal([]byte(`{"key":"k","form":"stepper","step":2}`), &declared); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal([]byte(`{"key":"k","form":"stepper"}`), &absent); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal([]byte(`{"key":"k","form":"stepper","step":0}`), &zero); err != nil {
		t.Fatal(err)
	}
	if got, err := declared.stepValue(); err != nil || got != 2 {
		t.Fatalf("a declared step of 2 reads as %d, %v", got, err)
	}
	if got, err := absent.stepValue(); err != nil || got != 1 {
		t.Fatalf("a row without a declared step reads as %d, %v; want 1", got, err)
	}
	if _, err := zero.stepValue(); err == nil {
		t.Fatal("a declared step of 0 is accepted")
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
