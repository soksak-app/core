package platform

import (
	"encoding/json"
	"math"
	"testing"
	"time"
)

// WriteJSON refuses the first number that JSON cannot carry with its path from the root, by the JSON names of struct fields, the
// indexes of lists and the keys of maps in the order of their text, and writes every other value as encoding/json does
// (docs/spec/hosts.md#rules).
// contract: host.json-write.refuses-a-number-json-cannot-carry
func TestWriteJSONRefusesANumberJSONCannotCarryWithItsPath(t *testing.T) {
	type inner struct {
		Width  float64 `json:"width"`
		Height float64
		hidden float64
	}
	type outer struct {
		inner
		Items []any          `json:"items,omitempty"`
		Named map[string]any `json:"named"`
		Skip  float64        `json:"-"`
	}
	cases := []struct {
		name  string
		value any
		want  string
	}{
		{"root", math.NaN(), "the value is NaN, which JSON cannot carry"},
		{"embedded field", outer{inner: inner{Width: math.Inf(1)}}, "width is Infinity, which JSON cannot carry"},
		{"field without a tag", outer{inner: inner{Height: math.Inf(-1)}}, "Height is -Infinity, which JSON cannot carry"},
		{"list", outer{Items: []any{1.0, []float64{2, math.NaN()}}}, "items[1][1] is NaN, which JSON cannot carry"},
		{"map keys in order", outer{Named: map[string]any{"b": math.NaN(), "a": math.Inf(1)}}, "named.a is Infinity, which JSON cannot carry"},
		{"pointer", map[string]*float64{"p": func() *float64 { v := math.Inf(1); return &v }()}, "p is Infinity, which JSON cannot carry"},
		{"number text", map[string]json.Number{"n": "+Inf"}, `n is the number text "+Inf", which JSON cannot carry`},
	}
	for _, c := range cases {
		if data, err := WriteJSON(c.value); err == nil || err.Error() != c.want {
			t.Errorf("%s: WriteJSON gives %s (%v), want the error %s", c.name, data, err, c.want)
		}
	}
	// A field that JSON leaves out, an unexported field, raw JSON and a type that writes its own JSON are not read.
	for name, value := range map[string]any{
		"left out":  outer{Skip: math.NaN(), inner: inner{hidden: math.NaN()}},
		"raw":       map[string]json.RawMessage{"r": json.RawMessage(`1`)},
		"marshaler": time.Unix(0, 0).UTC(),
		"plain":     map[string]any{"x": 1.5, "y": []any{nil, "t", true}},
	} {
		data, err := WriteJSON(value)
		want, _ := json.Marshal(value)
		if err != nil || string(data) != string(want) {
			t.Errorf("%s: WriteJSON gives %s (%v), want %s", name, data, err, want)
		}
	}
}
