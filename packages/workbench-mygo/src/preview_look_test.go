package workbench

import "testing"

// The preview cards take the design's card rules: the container is bg0 with the line border, the card is bg1 with the line2
// border, the head rule is the line token, the head text is fg2 in the head font, and the body text is fg2
// (docs/design/settings-projects-plugins.html, .c-pv, .card, .card-h, .card-b; docs/spec/settings.md#look).
func TestThePreviewCardsDrawTheDesignTokens(t *testing.T) {
	declared, err := Declared()
	if err != nil {
		t.Fatal(err)
	}
	palette, err := declared.DefaultPalette()
	if err != nil {
		t.Fatal(err)
	}
	look := previewLookOf(palette, "mono", 11.5)
	checks := []struct {
		name      string
		got, want any
	}{
		{"the head text color", look.HeadColor, palette.Fg2},
		{"the head rule", look.HeadRule, palette.Line},
		{"the card background", look.CardBackground, palette.Bg1},
		{"the card border", look.CardBorder, palette.Line2},
		{"the body text color", look.BodyColor, palette.Fg2},
		{"the container background", look.Background, palette.Bg0},
		{"the container border", look.Border, palette.Line},
		{"the head font", look.HeadFont, "mono"},
		{"the head size", look.HeadSize, float32(11.5)},
	}
	for _, c := range checks {
		if c.got != c.want {
			t.Errorf("%s = %v, want %v", c.name, c.got, c.want)
		}
	}
}

// The head font of the preview is the font setting when it is a mono font, and mono-system otherwise.
func TestThePreviewHeadUsesTheMonoFontOfTheFontSetting(t *testing.T) {
	for setting, want := range map[string]string{"mono-jet": "mono-jet", "mono-d2coding": "mono-d2coding", "sans-system": "mono-system"} {
		if got := monoPreviewFont(setting); got != want {
			t.Errorf("the preview head font for the font setting %q = %q, want %q", setting, got, want)
		}
	}
}

// The head text of the preview is 11.5 px at the base text size and scales with the size setting.
func TestThePreviewHeadTextScalesFromItsBaseSize(t *testing.T) {
	if got := headTextSize(13, 11.5, 13); got != 11.5 {
		t.Errorf("the head text size at the base size = %v, want 11.5", got)
	}
	if got := headTextSize(26, 11.5, 13); got != 23 {
		t.Errorf("the head text size at twice the base size = %v, want 23", got)
	}
}
