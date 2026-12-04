//go:build windows

package windows

import (
	"strings"
	"testing"

	sys "golang.org/x/sys/windows"
)

// contract: platform.windows.preferred-language.main-tag
func TestThePreferredLanguageIsTheMainTagOfTheFirstLanguage(t *testing.T) {
	for _, c := range []struct {
		languages []string
		want      string
	}{
		{[]string{"ko-KR", "en-US"}, "ko"},
		{[]string{"EN-us"}, "en"},
		{[]string{"zh-Hant-TW"}, "zh"},
		{[]string{"fil"}, "fil"},
	} {
		tag, err := mainLanguageTag(c.languages)
		if err != nil || tag != c.want {
			t.Fatalf("languages %q: tag %q, error %v, want %q", c.languages, tag, err, c.want)
		}
	}
	if _, err := mainLanguageTag(nil); err == nil || err.Error() != "preferred language: GetUserPreferredUILanguages names no language" {
		t.Fatalf("no language: error %v", err)
	}
}

// contract: platform.windows.preferred-language.main-tag
func TestThePreferredLanguageReadsTheFirstPreferredUILanguageOfTheUser(t *testing.T) {
	languages, err := sys.GetUserPreferredUILanguages(sys.MUI_LANGUAGE_NAME)
	if err != nil {
		t.Fatal(err)
	}
	tag, err := implementation{}.PreferredLanguage()
	if err != nil {
		t.Fatal(err)
	}
	if want := strings.ToLower(strings.SplitN(languages[0], "-", 2)[0]); tag != want {
		t.Fatalf("tag %q of the languages %q, want %q", tag, languages, want)
	}
}
