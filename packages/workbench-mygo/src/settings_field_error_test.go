package workbench

import (
	"testing"
)

// The help error of a field and the border of an invalid field are the error token of the palette, which the design draws with --err
// (.set-help--err and .set-input--invalid of settings.css, docs/spec/settings.md#controls).
func TestTheFieldErrorLineAndInvalidBorderDrawTheErrorToken(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	shell := &Shell{palette: palette}
	if got, want := shell.fieldErrorColor(), palette.No; got != want {
		t.Fatalf("the field error color = %v, want the error token %v", got, want)
	}
}
