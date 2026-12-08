package sok

import (
	"bytes"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode"
	"unicode/utf8"

	"github.com/soksak-app/core/packages/sok/go/src/platform"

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
	system, architecture, found := strings.Cut(key, "-")
	if !found || system == "" || architecture == "" || strings.Contains(architecture, "-") {
		t.Fatalf("CurrentPlatform() = %q, want <system>-<architecture>", key)
	}
}

// A replacement writes the whole file and leaves no temporary file in the folder.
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
	if err := replaceFileMode(path, []byte("#!/bin/sh\n"), 0o755); err != nil {
		t.Fatal(err)
	}
	entries, err := os.ReadDir(folder)
	if err != nil || len(entries) != 1 {
		t.Fatalf("folder holds %v, %v; want only state.json", entries, err)
	}
}

// A replacement in a folder that does not exist fails with the path of the file and leaves nothing. The reason is the text of the
// error of the system for a missing folder, which a creation of the file in that folder gives on the same system.
// contract: cli.output.replacement-in-a-missing-folder-is-refused
func TestAReplacementInAMissingFolderIsRefused(t *testing.T) {
	folder := t.TempDir()
	path := filepath.Join(folder, "missing", "state.json")
	_, createErr := os.Create(path)
	if !errors.Is(createErr, fs.ErrNotExist) {
		t.Fatalf("create %s in a missing folder = %v; want a missing path", path, createErr)
	}
	text := osReason(createErr)
	// The reason is the text of the system error with a lowercase first letter (contract
	// cli.file.errors-name-the-path-and-the-reason).
	first, size := utf8.DecodeRuneInString(text)
	want := path + ": " + string(unicode.ToLower(first)) + text[size:]
	err := replaceFile(path, []byte("{}"))
	if !errors.Is(err, fs.ErrNotExist) || err.Error() != want {
		t.Fatalf("replaceFile in a missing folder = %v; want %s", err, want)
	}
	if _, err := os.Stat(filepath.Join(folder, "missing")); !os.IsNotExist(err) {
		t.Fatalf("replaceFile created the missing folder: %v", err)
	}
}

// readOnlyReplacementPlatform creates the replacement file through the registered platform and hands it back open for reading
// only, so the write of a replacement fails with the error that the system gives for a write to such a file.
type readOnlyReplacementPlatform struct {
	platform.Platform
}

func (system readOnlyReplacementPlatform) CreateReplacementFile(path string) (*os.File, error) {
	created, err := system.Platform.CreateReplacementFile(path)
	if err != nil {
		return nil, err
	}
	if err := created.Close(); err != nil {
		return nil, err
	}
	return os.Open(created.Name())
}

// A write of a replacement that fails names the file and leaves no new file. The registered platform hands back the new file open
// for reading only, which makes the write fail on every system, and the reason is the text of the error that the system gives for
// a write to a file open for reading.
// contract: cli.output.replacement-write-failure-names-the-file
func TestAFailedWriteOfAReplacementNamesTheFile(t *testing.T) {
	folder := t.TempDir()
	probe := filepath.Join(t.TempDir(), "probe")
	if err := os.WriteFile(probe, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	reader, err := os.Open(probe)
	if err != nil {
		t.Fatal(err)
	}
	_, writeErr := reader.Write([]byte("{}"))
	if err := reader.Close(); err != nil {
		t.Fatal(err)
	}
	if writeErr == nil {
		t.Fatalf("a write to %s open for reading succeeded", probe)
	}
	previous, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	platform.Register(readOnlyReplacementPlatform{Platform: previous})
	t.Cleanup(func() { platform.Register(previous) })
	path := filepath.Join(folder, "state.json")
	want := path + ": " + osReason(writeErr)
	if err := replaceFile(path, []byte("{}")); err == nil || err.Error() != want {
		t.Fatalf("replaceFile with a failed write = %v; want %s", err, want)
	}
	entries, err := os.ReadDir(folder)
	if err != nil || len(entries) != 0 {
		t.Fatalf("folder holds %v, %v; want nothing", entries, err)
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
	// The refusal is the file error of the read, with the reason that the system gives for the missing file.
	missing := filepath.Join(folder, "missing.json")
	_, readErr := os.ReadFile(missing)
	if _, err := readJSONFile(folder, "missing.json"); err == nil || readErr == nil || err.Error() != fileError(missing, readErr).Error() {
		t.Fatalf("readJSONFile of a missing file = %v; want the file error of %v", err, readErr)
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
