package workbench

import "testing"

// The effective scheme of a mode: the mode system takes the system appearance, and dark and light are the schemes themselves.
func TestEffectiveSchemeFollowsTheSystemAppearance(t *testing.T) {
	cases := []struct {
		mode       string
		systemDark bool
		want       string
	}{
		{"system", true, "dark"},
		{"system", false, "light"},
		{"dark", false, "dark"},
		{"light", true, "light"},
	}
	for _, c := range cases {
		got, err := effectiveScheme(c.mode, c.systemDark)
		if err != nil || got != c.want {
			t.Fatalf("effectiveScheme(%q, %v) = %q, %v; want %q", c.mode, c.systemDark, got, err, c.want)
		}
	}
}

// A mode that no scheme defines is an explicit error, not a default scheme.
func TestEffectiveSchemeRefusesUnknownMode(t *testing.T) {
	if got, err := effectiveScheme("auto", true); err == nil {
		t.Fatalf("effectiveScheme(%q) = %q with no error; want an error that names the mode", "auto", got)
	}
}
