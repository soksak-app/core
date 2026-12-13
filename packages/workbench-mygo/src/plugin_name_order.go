package workbench

import (
	"unicode"

	"golang.org/x/text/collate"
	"golang.org/x/text/language"
	"golang.org/x/text/unicode/norm"
)

// The order of two plugin names in the pages Installed and Browse (docs/spec/settings.md#plugins, docs/spec/cases/plugin-name-order.json):
// the order of the locale ko, whatever the locale of the system is. The locale ko puts the Hangul syllables and the Chinese characters
// before the letters of the other scripts; golang.org/x/text/collate does not implement that reordering of the scripts, so the order
// decides between two scripts here and leaves the rest to the collator.

// scriptPlace is the place of the script of r in the locale ko: signs and digits, Hangul, Chinese characters, other letters.
func scriptPlace(r rune) int {
	switch {
	case unicode.Is(unicode.Hangul, r):
		return 1
	case unicode.Is(unicode.Han, r):
		return 2
	case unicode.IsLetter(r):
		return 3
	}
	return 0
}

// pluginNameOrder returns the comparison of two plugin names. A collator holds buffers of its own, so each sort takes its own comparison.
func pluginNameOrder() func(a, b string) int {
	whole := collate.New(language.Korean)
	base := collate.New(language.Korean, collate.Loose)
	return func(a, b string) int {
		left, right := []rune(norm.NFC.String(a)), []rune(norm.NFC.String(b))
		for i := range min(len(left), len(right)) {
			if base.CompareString(string(left[i]), string(right[i])) == 0 {
				continue
			}
			// The first letters that differ decide by their scripts, and letters of one script by the collator.
			if d := scriptPlace(left[i]) - scriptPlace(right[i]); d != 0 {
				return d
			}
			break
		}
		return whole.CompareString(a, b)
	}
}
