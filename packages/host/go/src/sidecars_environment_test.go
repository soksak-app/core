package host

import (
	"os"
	"slices"
	"strings"
	"testing"
)

// contract: sidecars.environment.sok-folder-first-on-path
func TestASidecarEnvironmentPutsTheSokFolderFirstOnPath(t *testing.T) {
	const sokFolder = "/fixture/soksak.app/Contents/MacOS"
	c, err := NewSidecars(nil, "")
	if err != nil {
		t.Fatalf("sidecars: %v", err)
	}
	c.sokFolder = sokFolder
	// The folders of the PATH are joined by the list separator of the system, which the environment keeps.
	list := func(folders ...string) string { return strings.Join(folders, string(os.PathListSeparator)) }
	c.SetEnvironment(func() (map[string]string, error) {
		return map[string]string{"PATH": list("/usr/bin", sokFolder, "/opt/bin")}, nil
	})
	environment, err := c.environment()
	if err != nil {
		t.Fatalf("environment: %v", err)
	}
	var path string
	count := 0
	for _, entry := range environment {
		if strings.HasPrefix(entry, "PATH=") {
			path = strings.TrimPrefix(entry, "PATH=")
			count++
		}
	}
	if want := list(sokFolder, "/usr/bin", "/opt/bin"); count != 1 || path != want {
		t.Fatalf("sidecar PATH: %d entries, %q, want one entry %q", count, path, want)
	}
}

// The environment of a sidecar holds one PATH entry: the first entry that the name rule of the platform names PATH takes the new
// list under its own name, and every other such entry is dropped. The rule of macOS and Linux is the exact name, and the rule of
// Windows ignores the letter case, where the logon environment names the entry Path (docs/spec/sidecars.md#processes-of-a-surface).
// contract: sidecars.environment.sok-folder-first-on-path
func TestTheSidecarPathTakesTheOnePathEntryOfTheNameRule(t *testing.T) {
	const sokFolder = "/fixture/sok"
	list := func(folders ...string) string { return strings.Join(folders, string(os.PathListSeparator)) }
	exact := func(name string) bool { return name == "PATH" }
	anyCase := func(name string) bool { return strings.EqualFold(name, "PATH") }
	base := []string{"HOME=/home/person", "Path=" + list("/usr/bin", sokFolder), "path=/other", "TERM=xterm"}
	for _, each := range []struct {
		rule func(string) bool
		want []string
	}{
		{exact, append(append([]string{}, base...), "PATH="+sokFolder)},
		{anyCase, []string{"HOME=/home/person", "Path=" + list(sokFolder, "/usr/bin"), "TERM=xterm"}},
	} {
		if got := sidecarPath(base, sokFolder, each.rule); !slices.Equal(got, each.want) {
			t.Fatalf("the sidecar environment is %q, want %q", got, each.want)
		}
	}
}
