package sok

// The length in characters of the address that sok open takes counts Unicode scalar values
// (docs/spec/cli.md#opening-an-address): the limit url.open of
// docs/spec/cases/text-lengths.json on the check of sok open, and the cases describeValues on the cut of a status value of the
// window description (docs/spec/cli.md#window-description).

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode/utf8"
)

// TestTheAddressLimitOfOpenCountsUnicodeScalarValues checks the address limit of sok open with the letter a and with a character
// outside the basic plane, after the prefix of the limit.
func TestTheAddressLimitOfOpenCountsUnicodeScalarValues(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "..", "docs", "spec", "cases", "text-lengths.json"))
	if err != nil {
		t.Fatal(err)
	}
	var cases struct {
		Character string `json:"character"`
		Limits    []struct {
			Name   string `json:"name"`
			Max    int    `json:"max"`
			Prefix string `json:"prefix"`
		} `json:"limits"`
	}
	if err := json.Unmarshal(text, &cases); err != nil {
		t.Fatal(err)
	}
	checks := map[string]func(string) error{
		"url.open": func(text string) error {
			if !checkOpenURL(text) {
				return errors.New("not an http or https address")
			}
			return nil
		},
	}
	held := 0
	for _, limit := range cases.Limits {
		check, ok := checks[limit.Name]
		if !ok {
			continue
		}
		held++
		// The text of count characters of the limit: its prefix, then the character.
		textOf := func(character string, count int) string {
			return limit.Prefix + strings.Repeat(character, count-utf8.RuneCountInString(limit.Prefix))
		}
		for _, character := range []string{"a", cases.Character} {
			if err := check(textOf(character, limit.Max)); err != nil {
				t.Errorf("%s refuses %d of %s: %v", limit.Name, limit.Max, character, err)
			}
			if check(textOf(character, limit.Max+1)) == nil {
				t.Errorf("%s accepts %d of %s", limit.Name, limit.Max+1, character)
			}
		}
	}
	if held != len(checks) {
		t.Fatalf("text-lengths.json holds %d of the %d address limits of sok open", held, len(checks))
	}
}

// TestTheStatusValueOfTheCompactDescriptionIsCutAtWholeScalarValues checks the cases "describeValues": the compact window
// description cuts the JSON text of a status value to its first characters, Unicode scalar values, with cut when it was cut
// (docs/spec/cli.md#window-description).
func TestTheStatusValueOfTheCompactDescriptionIsCutAtWholeScalarValues(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "..", "docs", "spec", "cases", "text-lengths.json"))
	if err != nil {
		t.Fatal(err)
	}
	var cases struct {
		Character      string `json:"character"`
		DescribeValues []struct {
			Count int  `json:"count"`
			Keep  int  `json:"keep"`
			Cut   bool `json:"cut"`
		} `json:"describeValues"`
	}
	if err := json.Unmarshal(text, &cases); err != nil {
		t.Fatal(err)
	}
	if len(cases.DescribeValues) == 0 {
		t.Fatal("text-lengths.json holds no describeValues")
	}
	for _, item := range cases.DescribeValues {
		for _, character := range []string{"a", cases.Character} {
			row := describeRow{fields: map[string]any{}, cutText: strings.Repeat(character, item.Count)}
			row.setValueText(describeValueChars)
			if got, want := row.fields["value"], strings.Repeat(character, item.Keep); got != want {
				t.Errorf("%d of %s is cut to %d characters, want %d", item.Count, character, utf8.RuneCountInString(got.(string)), item.Keep)
			}
			if _, cut := row.fields["cut"]; cut != item.Cut {
				t.Errorf("%d of %s gives cut %t, want %t", item.Count, character, cut, item.Cut)
			}
		}
	}
}
