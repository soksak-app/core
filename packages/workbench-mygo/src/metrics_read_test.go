package workbench

import "testing"

// Box reads a chrome metric of one to four lengths into the four sides, top right bottom left, as CSS writes a box, and refuses a value
// of five lengths, which the declaration form does not allow (docs/spec/settings.md#values). No declared metric is a box: a padding
// names one length for each side (F1987-33.04), so the case sets its own metric.
func TestBoxReadsAMetricOfOneToFourLengths(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	cases := []struct {
		value string
		want  [4]float64
	}{
		{"10px", [4]float64{10, 10, 10, 10}},
		{"0 5px", [4]float64{0, 5, 0, 5}},
		{"10px 12px 14px", [4]float64{10, 12, 14, 12}},
		{"10px 8px 8px 14px", [4]float64{10, 8, 8, 14}},
	}
	for _, c := range cases {
		got, ok := declared.WithChrome("sample-box", c.value).Box("sample-box")
		if !ok {
			t.Fatalf("sample-box %q is not read as a box", c.value)
		}
		if got != c.want {
			t.Fatalf("sample-box %q = %v; want %v", c.value, got, c.want)
		}
	}
	if _, ok := declared.WithChrome("sample-box", "1px 2px 3px 4px 5px").Box("sample-box"); ok {
		t.Fatal("a box of five lengths was accepted")
	}
}
