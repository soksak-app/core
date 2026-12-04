package sok

import (
	"encoding/json"
	"strings"
	"testing"
)

// A text over the bound is cut to the bound, backed up to the start of a character; a text within the bound is kept whole.
// contract: cli.event-bounds.cut-keeps-whole-characters
func TestCutTextKeepsWholeCharactersWithinTheBound(t *testing.T) {
	if text, cut := CutText("short", 5); text != "short" || cut {
		t.Fatalf("CutText(short, 5) = %q, %v", text, cut)
	}
	// "é" is two bytes, so a bound of 2 inside "aé" keeps only "a".
	if text, cut := CutText("aéb", 2); text != "a" || !cut {
		t.Fatalf("CutText(aéb, 2) = %q, %v", text, cut)
	}
	if text, cut := CutText([]byte("abcdef"), 3); text != "abc" || !cut {
		t.Fatalf("CutText(abcdef, 3) = %q, %v", text, cut)
	}
}

// A value whose text fits the bound is the compact JSON text with sorted keys and produced 0.
// contract: cli.event-bounds.value-within-the-bound-is-its-text
func TestBoundedMarshalOfAValueWithinTheBoundIsItsJSONText(t *testing.T) {
	value := map[string]any{"b": []any{1, "two", nil}, "a": json.RawMessage(`{"x":true}`)}
	text, produced, err := BoundedMarshal(value, 1024)
	if err != nil {
		t.Fatal(err)
	}
	if want := `{"a":{"x":true},"b":[1,"two",null]}`; string(text) != want || produced != 0 {
		t.Fatalf("BoundedMarshal = %s, %d; want %s, 0", text, produced, want)
	}
}

// A value whose text is over the bound gives the first limit bytes of the text and the number of bytes that the walk wrote,
// which is greater than the bound.
// contract: cli.event-bounds.value-over-the-bound-stops-at-the-bound
func TestBoundedMarshalOfAValueOverTheBoundStopsAtTheBound(t *testing.T) {
	value := map[string]any{"text": strings.Repeat("x", 100)}
	text, produced, err := BoundedMarshal(value, 20)
	if err != nil {
		t.Fatal(err)
	}
	if want := `{"text":"` + strings.Repeat("x", 11); string(text) != want {
		t.Fatalf("BoundedMarshal text = %s, want %s", text, want)
	}
	if produced <= 20 {
		t.Fatalf("BoundedMarshal produced = %d, want more than 20", produced)
	}
}
