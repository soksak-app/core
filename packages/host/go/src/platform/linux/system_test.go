//go:build linux

package linux

import (
	"strings"
	"testing"
)

// The name is the value of PRETTY_NAME, without the quotes and the backslashes that os-release(5) defines.
// contract: platform.linux.pretty-name-is-the-value-of-pretty-name
func TestThePrettyNameIsTheValueOfPrettyName(t *testing.T) {
	for _, c := range []struct{ text, name string }{
		{"NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 24.04.5 LTS\"\nID=ubuntu\n", "Ubuntu 24.04.5 LTS"},
		{"# comment\n\nPRETTY_NAME='Arch Linux'\n", "Arch Linux"},
		{"PRETTY_NAME=Debian\n", "Debian"},
		{"PRETTY_NAME=\"A \\\"quoted\\\" \\$name \\\\ \\`x\\`\"\n", "A \"quoted\" $name \\ `x`"},
	} {
		if name, err := prettyName(c.text, "os-release"); err != nil || name != c.name {
			t.Errorf("%q: %q, %v; want %q", c.text, name, err, c.name)
		}
	}
}

// A file without PRETTY_NAME and a value that is not one quoted or unquoted word sequence are errors that name the file and what
// it holds.
// contract: platform.linux.missing-or-malformed-pretty-name-names-the-file
func TestAMissingOrMalformedPrettyNameIsAnErrorThatNamesTheFile(t *testing.T) {
	const file = "/usr/lib/os-release"
	for _, c := range []struct{ text, found string }{
		{"NAME=Ubuntu\n", "has no PRETTY_NAME"},
		{"PRETTY_NAME=\"Ubuntu\n", "\"Ubuntu"},
		{"PRETTY_NAME=Ubuntu 24.04\n", "Ubuntu 24.04"},
		{"PRETTY_NAME=\"\"\n", "\"\""},
		{"PRETTY_NAME=\"a\" b\"\n", "\"a\" b\""},
	} {
		_, err := prettyName(c.text, file)
		if err == nil || !strings.Contains(err.Error(), file) || !strings.Contains(err.Error(), c.found) {
			t.Errorf("%q: %v", c.text, err)
		}
	}
}

// The version of the operating system on which the test runs is the pretty name of its os-release file.
// contract: platform.linux.os-version-is-the-pretty-name
func TestTheOSVersionIsThePrettyNameOfTheOSReleaseFile(t *testing.T) {
	version, err := implementation{}.OSVersion()
	if err != nil || version == "" {
		t.Fatalf("OSVersion answered %q, %v", version, err)
	}
}
