package workbench

import (
	"encoding/json"
	"math"
	"os"
	"testing"
)

// The picker reads the frame factor (docs/spec/text-size.md#rendering): each of its lengths and texts is the one that the case
// docs/spec/cases/picker-lengths.json gives at the text size, the radius and the frame factor of a case, as the page and gpuikit read it.
// contract: picker.lengths-are-the-steps-at-the-frame-factor
func TestThePickerLengthsAreTheStepsOfTheScaleAtTheFrameFactor(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/picker-lengths.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Size, Radius, Frame float64
			Lengths             map[string]float64
		}
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	for _, at := range file.Cases {
		got := pickerLengths(declared, at.Size, at.Radius, at.Frame)
		for name, want := range at.Lengths {
			value, ok := got[name]
			if !ok {
				t.Errorf("size %v, radius %v, frame %v: the picker has no length %s", at.Size, at.Radius, at.Frame, name)
				continue
			}
			if math.Abs(float64(value)-want) > 1e-3 {
				t.Errorf("size %v, radius %v, frame %v: %s = %v, want %v", at.Size, at.Radius, at.Frame, name, value, want)
			}
		}
	}
}
