package workbench

import "testing"

// readMetrics reads a box metric of one to four lengths into the four sides, top right bottom left, as the declaration writes it, and
// refuses a value of five lengths, which the declaration form does not allow (docs/spec/settings.md#values).
func TestReadMetricsReadsBoxMetricsOfOneToFourLengths(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	cases := []struct {
		value string
		want  [4]float32
	}{
		{"10px", [4]float32{10, 10, 10, 10}},
		{"0 5px", [4]float32{0, 5, 0, 5}},
		{"10px 12px 14px", [4]float32{10, 12, 14, 12}},
		{"10px 8px 8px 14px", [4]float32{10, 8, 8, 14}},
	}
	for _, c := range cases {
		m, err := readMetrics(declared.WithChrome("notice-item-pad", c.value))
		if err != nil {
			t.Fatalf("notice-item-pad %q: %v", c.value, err)
		}
		if m.noticeItemPad != c.want {
			t.Fatalf("notice-item-pad %q = %v; want %v", c.value, m.noticeItemPad, c.want)
		}
	}
	if _, err := readMetrics(declared.WithChrome("notice-item-pad", "1px 2px 3px 4px 5px")); err == nil {
		t.Fatal("a box of five lengths was accepted")
	}
}
