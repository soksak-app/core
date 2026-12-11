package workbench

import "testing"

// The head of the preview is the font token set-preview-font: the font setting when it is a mono font, and mono-system otherwise, as
// tokensOf of the page computes it (docs/spec/settings.md#theme-tokens). The colors, the sizes and the lines of the preview are the
// look of the parts of the spec, which the generator tests pin (F1987-61.06).
func TestThePreviewHeadUsesTheMonoFontOfTheFontSetting(t *testing.T) {
	for setting, want := range map[string]string{"mono-jet": "mono-jet", "mono-d2coding": "mono-d2coding", "sans-system": "mono-system"} {
		if got := monoPreviewFont(setting); got != want {
			t.Errorf("the preview head font for the font setting %q = %q, want %q", setting, got, want)
		}
	}
}
