package workbench

import (
	"slices"
	"testing"
)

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

// The mode control offers the declared choices, and the palette modes stay dark and light.
func TestModeChoicesAreTheDeclaredChoices(t *testing.T) {
	catalog, err := ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	if got, want := catalog.choices("mode"), []string{"dark", "light", "system"}; !slices.Equal(got, want) {
		t.Fatalf("choices(mode) = %v; want %v from settings.choices.mode", got, want)
	}
	if got, want := catalog.Modes, []string{"dark", "light"}; !slices.Equal(got, want) {
		t.Fatalf("palette modes = %v; want %v", got, want)
	}
}
