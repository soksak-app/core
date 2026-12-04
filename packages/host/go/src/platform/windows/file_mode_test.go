//go:build windows

package windows

import (
	"os"
	"path/filepath"
	"testing"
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
		if got := (implementation{}).ExecutableFile(path, info); got != want {
			t.Fatalf("%s: %v, want %v", name, got, want)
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
	if (implementation{}).ExecutableFile(directory, info) {
		t.Fatal("a directory is a program")
	}
}
