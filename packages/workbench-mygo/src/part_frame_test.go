package workbench

import (
	"encoding/json"
	"math"
	"os"
	"testing"
)

// A part follows the frame factor only when its look is of the frame (docs/spec/host-parity.md#structure-fields): the generator writes
// a step of a part of the frame as s.frameLength(s.step(..)) and a step of a part without it as s.step(..), and each is the length that
// the case docs/spec/cases/part-frame.json gives at the text size, the radius and the frame factor of a case, as gpuikit reads it.
// contract: part-frame.every-case
func TestAPartWithoutTheFrameDrawsEachStepAtNoFrameFactor(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/part-frame.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct {
			Size, Radius, Frame float64
			Step                string
			Framed, Unframed    float64
		}
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	if len(file.Cases) == 0 {
		t.Fatal("part-frame.json has no case")
	}
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatalf("the declarations are refused: %v", err)
	}
	for _, at := range file.Cases {
		// Set writes each change through the save sink, which the shell gives its store (shell.go); the case reads only the values.
		store, err := NewSettingsStore(nil, func(string, map[string]any, []string, func()) {})
		if err != nil {
			t.Fatalf("the settings store is refused: %v", err)
		}
		if err := store.Set(map[string]any{"size": at.Size, "radius": at.Radius, "textSize": at.Frame}, "common"); err != nil {
			t.Fatalf("size %v, radius %v, frame %v: the settings are refused: %v", at.Size, at.Radius, at.Frame, err)
		}
		s := &Shell{settings: store, options: ShellOptions{Declared: declared}}
		s.text = NewTextSize(shellText{s}, nil)
		if got := s.text.Frame(); got != at.Frame {
			t.Fatalf("size %v, radius %v: the frame factor is %v, want %v", at.Size, at.Radius, got, at.Frame)
		}
		if got := s.frameLength(s.step(at.Step)); math.Abs(float64(got)-at.Framed) > 1e-3 {
			t.Errorf("size %v, radius %v, frame %v: %s of a part of the frame = %v, want %v", at.Size, at.Radius, at.Frame, at.Step, got, at.Framed)
		}
		if got := s.step(at.Step); math.Abs(float64(got)-at.Unframed) > 1e-3 {
			t.Errorf("size %v, radius %v, frame %v: %s of a part without the frame = %v, want %v", at.Size, at.Radius, at.Frame, at.Step, got, at.Unframed)
		}
	}
}
