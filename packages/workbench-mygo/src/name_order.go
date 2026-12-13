package workbench

import (
	"cmp"
	"slices"
	"strings"
)

// nameOrderGroup is the group of a character in the name order: the ASCII characters that are no letters, then the Hangul syllables,
// then every other character.
func nameOrderGroup(character rune) int {
	switch {
	case character <= 0x7f && (character < 'a' || character > 'z'):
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
		return cmp.Or(cmp.Compare(nameOrderGroup(x), nameOrderGroup(y)), cmp.Compare(x, y))
	})
	return cmp.Or(order, strings.Compare(a, b))
}
