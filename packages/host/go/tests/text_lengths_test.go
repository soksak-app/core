package host_test

// The length in characters of the URL that the host opens, of the URL of a deep link, of the folder value of a grant, of the
// label of a tab state entry and of the title and the body of a system notification counts Unicode scalar values
// (docs/spec/plugins.md#opening-links, docs/spec/native-host.md, docs/spec/sidecars.md#requests,
// docs/spec/plugins.md#tab-reports): the limits url.link, url.deep-link, settings.value.folder, tab.state.label,
// notification.title and notification.body of docs/spec/cases/text-lengths.json on the checks of the host
// library. The grant checks only the longest folder value; an empty value is a folder that is not set.

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode/utf8"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// TestEachURLLimitOfTheHostCountsUnicodeScalarValues checks each text limit of the host with the letter a and with a character
// outside the basic plane, after the prefix of the limit.
func TestEachURLLimitOfTheHostCountsUnicodeScalarValues(t *testing.T) {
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
		"url.link": host.ValidateLink,
		"url.deep-link": func(text string) error {
			_, err := host.ParseDeepLink(text)
			return err
		},
		"settings.value.folder": func(text string) error { return host.CheckGrantValueLength("probe", "folder", text) },
		"tab.state.label": func(text string) error {
			return host.CheckTabStateEntry("tab-1", host.Record{"kept": true, "label": text})
		},
		"notification.title": func(text string) error {
			return host.ValidateNotification(host.NotificationRequest{Surface: "surface-1", Title: text, Body: "b"}, false)
		},
		"notification.body": func(text string) error {
			return host.ValidateNotification(host.NotificationRequest{Surface: "surface-1", Title: "t", Body: text}, false)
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
		t.Fatalf("text-lengths.json holds %d of the %d text limits of the host", held, len(checks))
	}
}
