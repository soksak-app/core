package host

import (
	"fmt"
	"testing"
)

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
// contract: page.start.window-background-from-stored-theme, page.start.snapshot-without-common-settings-fails-the-background
func TestASnapshotWithoutCommonSettingsFailsTheWindowBackground(t *testing.T) {
	if _, err := windowBackground(Record{}); err == nil {
		t.Fatal("a snapshot without common settings took a background, want an error")
	}
}

// A background that is not of the form #rrggbb is refused, with the error that the Rust host gives for it: the window takes no colour
// from it, and the error names the value (host parity, docs/spec/host-contract.md#contract-cases).
// contract: page.start.window-background-from-stored-theme, window.background.port-refuses-non-rrggbb
func TestAWindowBackgroundNotOfTheFormRRGGBBIsRefused(t *testing.T) {
	original := workbenchDeclaration
	defer func() { workbenchDeclaration = original }()
	for _, bg1 := range []string{"#123", "red"} {
		declaration := `{"settings":{"defaults":{"theme":"midnight","mode":"dark"}},"themes":[{"name":"midnight","dark":{"bg1":"` + bg1 + `"},"light":{"bg1":"#fefefe"}}]}`
		workbenchDeclaration = []byte(declaration)
		got, err := windowBackground(Record{"common": Record{}})
		want := fmt.Sprintf("colour %q is not of the form #rrggbb", bg1)
		if err == nil || err.Error() != want {
			t.Fatalf("bg1 %q: background %q, error %v, want the error %q", bg1, got, err, want)
		}
		if got != "" {
			t.Fatalf("bg1 %q: background %q, want none", bg1, got)
		}
	}
}
