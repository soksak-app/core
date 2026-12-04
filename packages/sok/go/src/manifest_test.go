package sok

import (
	"encoding/json"
	"testing"
)

// Versions compare by their numeric parts, so 1.10.0 is above 1.9.0.
// contract: cli.manifest.versions-compare-by-their-numeric-parts
func TestVersionsCompareByTheirNumericParts(t *testing.T) {
	cases := []struct {
		a, b string
		want int
	}{
		{"1.10.0", "1.9.0", 1},
		{"1.2.3", "1.2.3", 0},
		{"0.0.9", "0.1.0", -1},
		{"2.0.0", "10.0.0", -1},
	}
	for _, c := range cases {
		if got := compareVersion(c.a, c.b); got != c.want {
			t.Errorf("compareVersion(%s, %s) = %d, want %d", c.a, c.b, got, c.want)
		}
	}
}

// A range is one of the forms *, x.y.z, ^x.y.z, ~x.y.z, >=x.y.z and >=x.y.z <a.b.c with the lower bound below the upper
// bound, or a union of forms joined by " || "; any other text is no range.
// contract: cli.manifest.range-is-a-declared-form
func TestARangeIsOneOfTheDeclaredFormsOrAUnionOfThem(t *testing.T) {
	ranges := []string{"*", "1.2.3", "^1.2.3", "~0.0.1", ">=1.2.3", ">=1.0.0 <2.0.0", "^1.0.0 || >=3.0.0 <4.0.0"}
	for _, text := range ranges {
		if !isRange(text) {
			t.Errorf("isRange(%q) = false, want true", text)
		}
	}
	others := []any{"", "1.2", "01.2.3", "^~1.2.3", "~^1.2.3", ">=2.0.0 <1.0.0", ">=1.0.0  <2.0.0", "1.2.3 ||", "latest", 3}
	for _, value := range others {
		if isRange(value) {
			t.Errorf("isRange(%#v) = true, want false", value)
		}
	}
}

// The text of a value is the text that the template of the reader shows: null, a list joined by commas with null entries
// empty, [object Object], and undefined for an absent member; a length counts UTF-16 code units.
// contract: cli.manifest.value-text-follows-the-reader
func TestTheTextOfAValueIsTheTextOfTheReader(t *testing.T) {
	var value map[string]any
	if err := decodeNumbered([]byte(`{"list":[1,null,"a",true],"none":null,"object":{},"number":1.5}`), &value); err != nil {
		t.Fatal(err)
	}
	cases := []struct{ key, want string }{
		{"list", "1,,a,true"}, {"none", "null"}, {"object", "[object Object]"}, {"number", "1.5"}, {"missing", "undefined"},
	}
	for _, c := range cases {
		if got := jsFieldText(value, c.key); got != c.want {
			t.Errorf("jsFieldText(%s) = %q, want %q", c.key, got, c.want)
		}
	}
	if got := utf16Length("aé\U0001F600"); got != 4 {
		t.Fatalf("utf16Length = %d, want 4", got)
	}
}

// A side order holds left, right, top and bottom once each, and a module path is a .js path inside the package.
// contract: cli.manifest.side-order-and-module-path-follow-the-reader
func TestASideOrderAndAModulePathFollowTheReader(t *testing.T) {
	var orders []any
	if err := json.Unmarshal([]byte(`[["top","left","bottom","right"],["left","left","top","bottom"],["left","right","top"]]`), &orders); err != nil {
		t.Fatal(err)
	}
	for i, want := range []bool{true, false, false} {
		if got := isSideOrder(orders[i]); got != want {
			t.Errorf("isSideOrder(%v) = %v, want %v", orders[i], got, want)
		}
	}
	for path, want := range map[string]bool{"ui/page.js": true, "/ui/page.js": false, "ui/../page.js": false, "ui/page.mjs": false, "": false} {
		if got := isModulePath(path); got != want {
			t.Errorf("isModulePath(%q) = %v, want %v", path, got, want)
		}
	}
}
