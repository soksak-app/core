//go:build linux

package linux

// The system facts of Linux (host_api_system.h).

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"strings"
	"unicode"
)

var mainSpApplicationActive func() bool

func init() { bind("main_sp_application_active", &mainSpApplicationActive) }

// osReleaseFiles are the files that os-release(5) defines, in the order in which a reader reads them: /usr/lib/os-release only
// when /etc/os-release does not exist.
var osReleaseFiles = []string{"/etc/os-release", "/usr/lib/os-release"}

// OSVersion returns the name and version of the Linux distribution, such as "Ubuntu 24.04.5 LTS": PRETTY_NAME of os-release(5).
// On macOS the version is the product version, the release of the system that ships the frameworks; on Linux the distribution
// ships GTK, WebKitGTK and the rest of the user space, so its release is the product version, and the kernel release of uname is
// not. PRETTY_NAME is the field that names the distribution and its release for a person; VERSION_ID alone does not name the
// distribution, and a distribution without releases, such as Arch Linux, has none. No library of the dependencies of the module
// reads os-release.
func (implementation) OSVersion() (string, error) {
	for _, file := range osReleaseFiles {
		text, err := os.ReadFile(file)
		if errors.Is(err, fs.ErrNotExist) {
			continue
		}
		if err != nil {
			return "", err
		}
		return prettyName(string(text), file)
	}
	return "", fmt.Errorf("%s do not exist", strings.Join(osReleaseFiles, " and "))
}

// prettyName returns the value of the last PRETTY_NAME assignment of the os-release text that file holds. A value is a
// double-quoted string whose backslash escapes only `$`, `"`, `\` and "`", a single-quoted string without a single quote, or an
// unquoted string without white space, quotes, backslashes, `$` and "`" (os-release(5) takes the syntax of shell assignments);
// any other value and an empty value are errors that name the file and the value.
func prettyName(text, file string) (string, error) {
	raw, found := "", false
	for _, line := range strings.Split(text, "\n") {
		if value, ok := strings.CutPrefix(line, "PRETTY_NAME="); ok {
			raw, found = value, true
		}
	}
	if !found {
		return "", fmt.Errorf("%s has no PRETTY_NAME", file)
	}
	refused := fmt.Errorf("%s: PRETTY_NAME has the value %s, not a nonempty value of os-release(5)", file, raw)
	var value strings.Builder
	switch {
	case len(raw) >= 2 && raw[0] == '"' && raw[len(raw)-1] == '"':
		inner := []rune(raw[1 : len(raw)-1])
		for index := 0; index < len(inner); index++ {
			switch inner[index] {
			case '\\':
				index++
				if index == len(inner) || !strings.ContainsRune("$\"\\`", inner[index]) {
					return "", refused
				}
				value.WriteRune(inner[index])
			case '$', '"', '`':
				return "", refused
			default:
				value.WriteRune(inner[index])
			}
		}
	case len(raw) >= 2 && raw[0] == '\'' && raw[len(raw)-1] == '\'':
		inner := raw[1 : len(raw)-1]
		if strings.ContainsRune(inner, '\'') {
			return "", refused
		}
		value.WriteString(inner)
	default:
		if strings.ContainsFunc(raw, func(character rune) bool {
			return unicode.IsSpace(character) || strings.ContainsRune("\"'\\$`", character)
		}) {
			return "", refused
		}
		value.WriteString(raw)
	}
	if value.Len() == 0 {
		return "", refused
	}
	return value.String(), nil
}

// ApplicationActive reports whether a window of the application holds the focus of the window manager.
func (implementation) ApplicationActive() (bool, error) {
	return mainSpApplicationActive(), nil
}
