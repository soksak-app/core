//go:build windows

package windows

import (
	"os"
	"path/filepath"
	"slices"
	"testing"
)

// contract: platform.windows.file-mode.program-extensions
func TestAnExecutableFileIsARegularFileWithAProgramExtension(t *testing.T) {
	system := selectedPlatform(t)
	folder := t.TempDir()
	t.Setenv("PATHEXT", ".EXE;.CMD")
	for name, want := range map[string]bool{"sok.exe": true, "run.CMD": true, "sok": false, "tool.ps1": false} {
		path := filepath.Join(folder, name)
		if err := os.WriteFile(path, nil, 0o644); err != nil {
			t.Fatal(err)
		}
		info, err := os.Stat(path)
		if err != nil {
			t.Fatal(err)
		}
		if got := system.ExecutableFile(path, info); got != want {
			t.Fatalf("%s: %v, want %v", name, got, want)
		}
	}
	t.Setenv("PATHEXT", "")
	path := filepath.Join(folder, "run.bat")
	if err := os.WriteFile(path, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	if !system.ExecutableFile(path, info) {
		t.Fatal("run.bat is no program under the default list .COM;.EXE;.BAT;.CMD")
	}
	directory := filepath.Join(folder, "bin.exe")
	if err := os.Mkdir(directory, 0o755); err != nil {
		t.Fatal(err)
	}
	if info, err := os.Stat(directory); err != nil || system.ExecutableFile(directory, info) {
		t.Fatalf("a directory is a program: %v", err)
	}
}

// contract: platform.windows.file-mode.program-extensions
func TestTheProgramNameDropsAProgramExtension(t *testing.T) {
	system := selectedPlatform(t)
	t.Setenv("PATHEXT", ".EXE;.CMD")
	for path, want := range map[string]string{`C:\bin\sok.exe`: "sok", `C:\bin\sok.EXE`: "sok", `C:\bin\sok`: "sok", `C:\bin\sok.txt`: "sok.txt"} {
		if got := system.ProgramName(path); got != want {
			t.Fatalf("%s: %q, want %q", path, got, want)
		}
	}
}

// contract: platform.windows.file-mode.program-extensions
func TestTheProgramFileNamesFollowPathext(t *testing.T) {
	system := selectedPlatform(t)
	t.Setenv("PATHEXT", ".COM;.EXE;.CMD")
	for name, want := range map[string][]string{
		"sok":     {"sok.com", "sok.exe", "sok.cmd"},
		"sok.exe": {"sok.exe"},
		"sok.txt": {"sok.txt.com", "sok.txt.exe", "sok.txt.cmd"},
	} {
		if got := system.ProgramFileNames(name); !slices.Equal(got, want) {
			t.Fatalf("%s: %q, want %q", name, got, want)
		}
	}
}
