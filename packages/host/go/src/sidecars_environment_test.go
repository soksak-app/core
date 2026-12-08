package host

import (
	"os"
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
