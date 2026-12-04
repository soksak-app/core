//go:build windows

package windows

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode/utf16"

	sys "golang.org/x/sys/windows"
)

// contract: platform.windows.file-mode.program-extensions
func TestAProgramHasAnExtensionOfPathext(t *testing.T) {
	const extensions = ".COM;.EXE;.BAT;.CMD;.PS1"
	for _, program := range []string{"tool.exe", "tool.EXE", "run.cmd", "x.Ps1"} {
		if !programExtension(program, extensions) {
			t.Fatalf("%s is no program", program)
		}
	}
	for _, other := range []string{"tool", "tool.sh", "notes.txt", "tool.exe.txt"} {
		if programExtension(other, extensions) {
			t.Fatalf("%s is a program", other)
		}
	}
	if !programExtension("tool.bat", "") || programExtension("tool.ps1", "") {
		t.Fatal("the default list is not .COM;.EXE;.BAT;.CMD")
	}
}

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
func TestAPathextThatIsNoUnicodeTextIsAnError(t *testing.T) {
	if got, err := programExtensionsOf(utf16.Encode([]rune(".EXE;.CMD"))); err != nil || got != ".EXE;.CMD" {
		t.Fatalf("extensions %q, %v, want .EXE;.CMD", got, err)
	}
	if got, err := programExtensionsOf(nil); err != nil || got != "" {
		t.Fatalf("extensions %q, %v of an empty value, want none", got, err)
	}
	if _, err := programExtensionsOf([]uint16{'.', 0xD800}); err == nil || !strings.HasPrefix(err.Error(), "PATHEXT holds no Unicode text") {
		t.Fatalf("error %v, want that PATHEXT holds no Unicode text", err)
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
