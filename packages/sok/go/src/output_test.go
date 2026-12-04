package sok

import (
	"bytes"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"

	// The command registers the implementation of the operating system that runs it, as cmd/sok does.
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/linux"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/windows"
)

// The platform key is the operating system and the architecture of the running sok.
// contract: cli.output.platform-key-is-the-system-and-the-architecture
func TestTheCurrentPlatformIsTheOperatingSystemAndTheArchitecture(t *testing.T) {
	key, err := CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	if !strings.HasPrefix(key, runtime.GOOS+"-") || len(key) == len(runtime.GOOS)+1 {
		t.Fatalf("CurrentPlatform() = %q, want %s-<arch>", key, runtime.GOOS)
	}
}

// A replacement writes the whole file with private access and leaves no temporary file in the folder.
// contract: cli.output.replacement-writes-the-whole-file
func TestAReplacementWritesTheWholeFileAndLeavesNoTemporaryFile(t *testing.T) {
	folder := t.TempDir()
	path := filepath.Join(folder, "state.json")
	if err := os.WriteFile(path, []byte(`{"old":true}`), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := replaceFile(path, []byte(`{"new":true}`)); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(path)
	if err != nil || string(data) != `{"new":true}` {
		t.Fatalf("replaced file = %q, %v", data, err)
	}
	if info, err := os.Stat(path); err != nil || (runtime.GOOS != "windows" && info.Mode().Perm() != 0o600) {
		t.Fatalf("replaced file mode = %v, %v; want 0600", info.Mode().Perm(), err)
	}
	if err := replaceFileMode(path, []byte("#!/bin/sh\n"), 0o755); err != nil {
		t.Fatal(err)
	}
	if info, err := os.Stat(path); err != nil || (runtime.GOOS != "windows" && info.Mode().Perm() != 0o755) {
		t.Fatalf("replaced file mode = %v, %v; want 0755", info.Mode().Perm(), err)
	}
	entries, err := os.ReadDir(folder)
	if err != nil || len(entries) != 1 {
		t.Fatalf("folder holds %v, %v; want only state.json", entries, err)
	}
}

// A replacement in a folder that does not exist fails and leaves nothing.
// contract: cli.output.replacement-in-a-missing-folder-is-refused
func TestAReplacementInAMissingFolderIsRefused(t *testing.T) {
	folder := t.TempDir()
	err := replaceFile(filepath.Join(folder, "missing", "state.json"), []byte("{}"))
	if err == nil || !strings.HasSuffix(err.Error(), ": no such file or directory") {
		t.Fatalf("replaceFile in a missing folder = %v", err)
	}
	if _, err := os.Stat(filepath.Join(folder, "missing")); !os.IsNotExist(err) {
		t.Fatalf("replaceFile created the missing folder: %v", err)
	}
}

// A JSON file that is missing or not JSON is refused with its path.
// contract: cli.output.json-file-is-refused-with-its-path
func TestAJSONFileIsReadOrRefusedWithItsPath(t *testing.T) {
	folder := t.TempDir()
	if err := os.WriteFile(filepath.Join(folder, "plugin.json"), []byte(`{"id":"probe","order":[1,2]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	value, err := readJSONFile(folder, "plugin.json")
	if err != nil {
		t.Fatal(err)
	}
	if object, ok := value.(map[string]any); !ok || object["id"] != "probe" {
		t.Fatalf("readJSONFile = %#v", value)
	}
	if err := os.WriteFile(filepath.Join(folder, "broken.json"), []byte(`{"id":`), 0o600); err != nil {
		t.Fatal(err)
	}
	if _, err := readJSONFile(folder, "broken.json"); err == nil || !strings.HasPrefix(err.Error(), filepath.Join(folder, "broken.json")+" is not valid JSON: ") {
		t.Fatalf("readJSONFile of broken JSON = %v", err)
	}
	if _, err := readJSONFile(folder, "missing.json"); err == nil || err.Error() != filepath.Join(folder, "missing.json")+": no such file or directory" {
		t.Fatalf("readJSONFile of a missing file = %v", err)
	}
}

// A result is written with two-space indentation and a final line feed, and &, < and > of a path are written unchanged.
// contract: cli.output.result-keeps-html-characters
func TestAResultIsWrittenIndentedWithoutHTMLEscapes(t *testing.T) {
	var out bytes.Buffer
	if err := printJSON(&out, map[string]any{"path": "/a&b/<c>", "ended": true}); err != nil {
		t.Fatal(err)
	}
	if want := "{\n  \"ended\": true,\n  \"path\": \"/a&b/<c>\"\n}\n"; out.String() != want {
		t.Fatalf("printJSON wrote %q, want %q", out.String(), want)
	}
}
