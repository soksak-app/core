package workbench

import (
	"cmp"
	"slices"
	"strings"
)

// nameGroup is the group of a character in the name order: ASCII characters that are no letters, then the Hangul syllables, then every
// other one.
func nameGroup(character rune) int {
	switch {
	case character < 0x80 && (character < 'a' || character > 'z'):
		return 0
	case character >= 0xac00 && character <= 0xd7a3:
		return 1
	}
	return 2
}

// compareNames compares two plugin names for a list that is sorted by name: without letter case in the name order, then by code point
// (docs/spec/settings.md#installed).
func compareNames(a, b string) int {
	order := slices.CompareFunc([]rune(strings.ToLower(a)), []rune(strings.ToLower(b)), func(x, y rune) int {
		return cmp.Or(cmp.Compare(nameGroup(x), nameGroup(y)), cmp.Compare(x, y))
	})
	return cmp.Or(order, slices.Compare([]rune(a), []rune(b)))
}
