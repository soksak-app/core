package host

import "testing"

// A new window opens with the bg1 of its stored theme and mode, so a light or non-midnight theme opens with its own colour.
// contract: page.start.window-background-from-stored-theme
func TestAWindowOpensWithTheBackgroundOfItsStoredTheme(t *testing.T) {
	cases := []struct {
		name   string
		common Record
		want   string
	}{
		{"nord dark", Record{"theme": "nord", "mode": "dark"}, "#13161b"},
		{"midnight light", Record{"theme": "midnight", "mode": "light"}, "#fefefe"},
		{"declared defaults without stored settings", Record{}, "#12141c"},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			got, err := windowBackground(Record{"common": c.common})
			if err != nil {
				t.Fatalf("windowBackground: %v", err)
			}
			if got != c.want {
				t.Fatalf("background %q, want %q", got, c.want)
			}
		})
	}
}

// An unknown stored theme fails the window background, and no colour is substituted for it.
// contract: page.start.window-background-from-stored-theme
func TestAnUnknownStoredThemeFailsTheWindowBackground(t *testing.T) {
	got, err := windowBackground(Record{"common": Record{"theme": "no-such-theme"}})
	if err == nil {
		t.Fatalf("background %q for an unknown theme, want an error", got)
	}
	if got != "" {
		t.Fatalf("background %q for an unknown theme, want none", got)
	}
}

// A snapshot without common settings fails the window background, because the snapshot always carries them.
// contract: page.start.window-background-from-stored-theme
func TestASnapshotWithoutCommonSettingsFailsTheWindowBackground(t *testing.T) {
	if _, err := windowBackground(Record{}); err == nil {
		t.Fatal("a snapshot without common settings took a background, want an error")
	}
}
