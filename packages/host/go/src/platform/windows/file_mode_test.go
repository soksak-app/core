//go:build windows

package windows

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	sys "golang.org/x/sys/windows"
)

// contract: platform.windows.file-mode.program-extensions
func TestAnExecutableFileIsARegularFileWithAProgramExtension(t *testing.T) {
	folder := t.TempDir()
	t.Setenv("PATHEXT", ".EXE;.CMD")
	for name, want := range map[string]bool{"tool.exe": true, "tool": false, "tool.txt": false} {
		path := filepath.Join(folder, name)
		if err := os.WriteFile(path, nil, 0o644); err != nil {
			t.Fatal(err)
		}
		info, err := os.Stat(path)
		if err != nil {
			t.Fatal(err)
		}
		if got, err := (implementation{}).ExecutableFile(path, info); err != nil || got != want {
			t.Fatalf("%s: %v, %v, want %v", name, got, err, want)
		}
	}
	directory := filepath.Join(folder, "bin.exe")
	if err := os.Mkdir(directory, 0o755); err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(directory)
	if err != nil {
		t.Fatal(err)
	}
	if executable, err := (implementation{}).ExecutableFile(directory, info); err != nil || executable {
		t.Fatalf("a directory is a program: %v, %v", executable, err)
	}
}

// contract: platform.windows.file-mode.program-extensions
func TestAPathextThatIsNoUnicodeTextIsRefused(t *testing.T) {
	// The restore of the variable at the end of the test; the value below holds a code unit without its pair, which no Go string holds.
	t.Setenv("PATHEXT", ".EXE")
	value := []uint16{'.', 'E', 'X', 'E', 0xD800, 0}
	name, err := sys.UTF16PtrFromString("PATHEXT")
	if err != nil {
		t.Fatal(err)
	}
	if err := sys.SetEnvironmentVariable(name, &value[0]); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "tool.exe")
	if err := os.WriteFile(path, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	if executable, err := (implementation{}).ExecutableFile(path, info); err == nil || !strings.HasPrefix(err.Error(), "PATHEXT holds no Unicode text") {
		t.Fatalf("executable %v, error %v, want that PATHEXT holds no Unicode text", executable, err)
	}
}
