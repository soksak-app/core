//go:build windows

package windows

// The system preferred language. Windows has no Dock and the host builds no application menu there yet, so the Dock menu and the
// application menu return "not implemented on windows" (unsupported.go).

import (
	"errors"
	"fmt"
	"strings"

	sys "golang.org/x/sys/windows"
)

// PreferredLanguage returns the main tag of the first preferred UI language of the user (GetUserPreferredUILanguages), for
// example "ko" of "ko-KR". The caller decides whether that tag is a language of the contract table.
func (implementation) PreferredLanguage() (string, error) {
	languages, err := sys.GetUserPreferredUILanguages(sys.MUI_LANGUAGE_NAME)
	if err != nil {
		return "", fmt.Errorf("preferred language: GetUserPreferredUILanguages: %w", err)
	}
	return mainLanguageTag(languages)
}

// mainLanguageTag returns the primary subtag of the first language name in lower case: the part before the first hyphen of
// a BCP 47 name, as the Linux host takes the part before the territory.
func mainLanguageTag(languages []string) (string, error) {
	if len(languages) == 0 || languages[0] == "" {
		return "", errors.New("preferred language: GetUserPreferredUILanguages names no language")
	}
	tag := languages[0]
	if hyphen := strings.IndexByte(tag, '-'); hyphen >= 0 {
		tag = tag[:hyphen]
	}
	return strings.ToLower(tag), nil
}
