package workbench

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// textLengthCases is docs/spec/cases/text-lengths.json.
type textLengthCases struct {
	Character string `json:"character"`
	Limits    []struct {
		Name string `json:"name"`
		Min  int    `json:"min"`
		Max  int    `json:"max"`
	} `json:"limits"`
	Refusals []struct {
		Prefix string `json:"prefix"`
		Count  int    `json:"count"`
		Keep   int    `json:"keep"`
	} `json:"refusals"`
	ErrorLines []struct {
		Count int `json:"count"`
		Title int `json:"title"`
		Text  int `json:"text"`
	} `json:"errorLines"`
}

func readTextLengthCases(t *testing.T) textLengthCases {
	t.Helper()
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "text-lengths.json"))
	if err != nil {
		t.Fatal(err)
	}
	var cases textLengthCases
	if err := json.Unmarshal(text, &cases); err != nil {
		t.Fatal(err)
	}
	return cases
}

// textLengthCheck returns the check of the limit name, which returns nil for an accepted text.
func textLengthCheck(t *testing.T, name string) func(text string) error {
	t.Helper()
	quoted := func(text string) json.RawMessage {
		encoded, _ := json.Marshal(text)
		return encoded
	}
	switch name {
	case "tab.title", "tab.footer", "tab.error":
		return func(text string) error { return checkTabReport(name, text) }
	case "notice.title":
		return func(text string) error {
			_, err := checkNoticeFields(map[string]json.RawMessage{"kind": quoted("info"), "title": quoted(text)})
			return err
		}
	case "notice.text":
		return func(text string) error {
			_, err := checkNoticeFields(map[string]json.RawMessage{"kind": quoted("info"), "title": quoted("t"), "text": quoted(text)})
			return err
		}
	case "notice.action.label":
		return func(text string) error {
			action, _ := json.Marshal(map[string]string{"label": text, "command": "core.app.quit"})
			_, err := checkNoticeAction(action)
			if err != nil && strings.Contains(err.Error(), "label") {
				return err
			}
			return nil
		}
	case "group.name":
		// The name that core.group.rename and a group of core.layout.plan take.
		return func(text string) error {
			_, err := layout.GroupName(text)
			return err
		}
	case "group.request":
		return func(text string) error {
			_, err := groupRequest(groupCreateParam{Request: quoted(text)})
			return err
		}
	}
	t.Fatalf("the limit %s has no check in the mygo workbench", name)
	return nil
}

// TestEachLimitOfATabReportAndOfANoticeCountsUnicodeScalarValues checks each limit of text-lengths.json with the letter a and with a
// character outside the basic plane (docs/spec/plugins.md#tab-reports, docs/spec/notifications.md#notices).
func TestEachLimitOfATabReportAndOfANoticeCountsUnicodeScalarValues(t *testing.T) {
	cases := readTextLengthCases(t)
	for _, limit := range cases.Limits {
		check := textLengthCheck(t, limit.Name)
		for _, character := range []string{"a", cases.Character} {
			if err := check(strings.Repeat(character, limit.Max)); err != nil {
				t.Errorf("%s refuses %d of %s: %v", limit.Name, limit.Max, character, err)
			}
			if check(strings.Repeat(character, limit.Max+1)) == nil {
				t.Errorf("%s accepts %d of %s", limit.Name, limit.Max+1, character)
			}
		}
		if limit.Min > 0 && check(strings.Repeat("a", limit.Min-1)) == nil {
			t.Errorf("%s accepts %d characters", limit.Name, limit.Min-1)
		}
	}
}

// TestTheCutOfARefusedOperationOfATabKeepsWholeScalarValues checks the shown text of each refusal of text-lengths.json.
func TestTheCutOfARefusedOperationOfATabKeepsWholeScalarValues(t *testing.T) {
	cases := readTextLengthCases(t)
	for _, refusal := range cases.Refusals {
		shown, _ := tabRefusal(refusal.Prefix, strings.Repeat(cases.Character, refusal.Count))
		want := refusal.Prefix + strings.Repeat(cases.Character, refusal.Keep)
		if refusal.Keep < refusal.Count {
			want += "…"
		}
		if shown != want {
			t.Errorf("a cause of %d characters shows %d characters, want %d", refusal.Count, len([]rune(shown)), len([]rune(want)))
		}
	}
}

// TestTheTitleAndTheTextOfAnErrorLineCountScalarValues checks the split of each error line of text-lengths.json.
func TestTheTitleAndTheTextOfAnErrorLineCountScalarValues(t *testing.T) {
	cases := readTextLengthCases(t)
	for _, line := range cases.ErrorLines {
		title, text := splitNotice(strings.Repeat(cases.Character, line.Count))
		if title != strings.Repeat(cases.Character, line.Title) || text != strings.Repeat(cases.Character, line.Text) {
			t.Errorf("a line of %d characters gives a title of %d and a text of %d characters", line.Count, len([]rune(title)), len([]rune(text)))
		}
	}
}
