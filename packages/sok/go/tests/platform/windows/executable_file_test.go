//go:build windows

package windows

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	sys "golang.org/x/sys/windows"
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
		if got, err := system.ExecutableFile(path, info); err != nil || got != want {
			t.Fatalf("%s: %v, %v, want %v", name, got, err, want)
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
	if executable, err := system.ExecutableFile(path, info); err != nil || !executable {
		t.Fatal("run.bat is no program under the default list .COM;.EXE;.BAT;.CMD")
	}
	directory := filepath.Join(folder, "bin.exe")
	if err := os.Mkdir(directory, 0o755); err != nil {
		t.Fatal(err)
	}
	info, err = os.Stat(directory)
	if err != nil {
		t.Fatal(err)
	}
	if executable, err := system.ExecutableFile(directory, info); err != nil || executable {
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
	if executable, err := selectedPlatform(t).ExecutableFile(path, info); err == nil || !strings.HasPrefix(err.Error(), "PATHEXT holds no Unicode text") {
		t.Fatalf("executable %v, error %v, want that PATHEXT holds no Unicode text", executable, err)
	}
}

// contract: platform.windows.file-mode.program-extensions
func TestTheProgramNameDropsAProgramExtension(t *testing.T) {
	system := selectedPlatform(t)
	t.Setenv("PATHEXT", ".EXE;.CMD")
	for path, want := range map[string]string{`C:\bin\sok.exe`: "sok", `C:\bin\sok.EXE`: "sok", `C:\bin\sok`: "sok", `C:\bin\sok.txt`: "sok.txt"} {
		if got, err := system.ProgramName(path); err != nil || got != want {
			t.Fatalf("%s: %q, %v, want %q", path, got, err, want)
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
		if got, err := system.ProgramFileNames(name); err != nil || !slices.Equal(got, want) {
			t.Fatalf("%s: %q, %v, want %q", name, got, err, want)
		}
	}
}
