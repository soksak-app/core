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

// The names of the environment of Windows are not case sensitive, so PATH in any letter case names the PATH, as the logon
// environment names it Path (docs/spec/sidecars.md#processes-of-a-surface).
// contract: sidecars.environment.sok-folder-first-on-path
func TestThePathVariableIsNamedInAnyLetterCase(t *testing.T) {
	for name, want := range map[string]bool{"PATH": true, "Path": true, "path": true, "PATHEXT": false, "": false} {
		if got := (implementation{}).PathVariable(name); got != want {
			t.Fatalf("PathVariable(%q) = %v, want %v", name, got, want)
		}
	}
}

// The bits map to the rights of the access list, and the access list of a mode holds the entry of the owner and, for any bit of the
// others, the entry of Everyone; a directory passes its entries to new files and directories.
// contract: platform.windows.file-mode.access-list-mapping
func TestTheBitsMapToTheRightsOfTheAccessList(t *testing.T) {
	for _, c := range []struct {
		mask    uint32
		execute bool
		want    uint32
	}{{0x1f01ff, true, 0o7}, {0x1f01ff, false, 0o6}, {0x8000_0000, true, 0o4}} {
		if got := maskBits(c.mask, c.execute); got != c.want {
			t.Errorf("the bits of the mask %#x with execute %v are %o, want %o", c.mask, c.execute, got, c.want)
		}
	}
	for bits, want := range map[uint32]string{0o7: "FA", 0o6: "FRFWSD", 0o5: "FRFX"} {
		if got := modeRights(bits); got != want {
			t.Errorf("the rights of %o are %s, want %s", bits, got, want)
		}
	}
	if got, want := modeAccess("S-1-5-21-1", 0o755, false), "D:P(A;;FA;;;S-1-5-21-1)(A;;FRFX;;;WD)"; got != want {
		t.Errorf("the access list of 755 is %s, want %s", got, want)
	}
	if got, want := modeAccess("S-1-5-21-1", 0o700, true), "D:P(A;OICI;FA;;;S-1-5-21-1)"; got != want {
		t.Errorf("the access list of a directory of 700 is %s, want %s", got, want)
	}
}

// A private file reads 0600, a private directory 0700, and a file that a private directory passes its entry to reads 0600.
// contract: platform.windows.file-mode.access-list-mapping
func TestAPrivateFileReads0600AndAPrivateDirectory0700(t *testing.T) {
	directory := filepath.Join(t.TempDir(), "private")
	if err := (implementation{}).CreatePrivateDirectories(directory); err != nil {
		t.Fatal(err)
	}
	file := filepath.Join(directory, "state.json")
	created, err := (implementation{}).CreatePrivateFile(file)
	if err != nil {
		t.Fatal(err)
	}
	if err := created.Close(); err != nil {
		t.Fatal(err)
	}
	inherited := filepath.Join(directory, "inherited")
	if err := os.WriteFile(inherited, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	for path, want := range map[string]uint32{directory: 0o700, file: 0o600, inherited: 0o600} {
		if got, err := (implementation{}).FileMode(path); err != nil || got != want {
			t.Errorf("the mode of %s is %o %v, want %o", path, got, err, want)
		}
	}
}

// A written mode reads back with the bits of the owner and of the others, x only for a directory or a program file.
// contract: platform.windows.file-mode.access-list-mapping
func TestAWrittenModeReadsBackWithItsBits(t *testing.T) {
	folder := t.TempDir()
	program := filepath.Join(folder, "tool.exe")
	script := filepath.Join(folder, "tool")
	for _, path := range []string{program, script} {
		if err := os.WriteFile(path, nil, 0o644); err != nil {
			t.Fatal(err)
		}
	}
	for _, c := range []struct {
		path       string
		mode, want uint32
	}{{program, 0o755, 0o755}, {program, 0o644, 0o644}, {program, 0o700, 0o700}, {program, 0o750, 0o700}, {script, 0o755, 0o644}, {script, 0o600, 0o600}} {
		if err := (implementation{}).SetFileMode(c.path, c.mode); err != nil {
			t.Fatal(err)
		}
		if got, err := (implementation{}).FileMode(c.path); err != nil || got != c.want {
			t.Errorf("%s with the mode %o reads %o %v, want %o", c.path, c.mode, got, err, c.want)
		}
	}
	home := filepath.Join(folder, "home")
	if err := os.Mkdir(home, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).SetFileMode(home, 0o700); err != nil {
		t.Fatal(err)
	}
	if got, err := (implementation{}).FileMode(home); err != nil || got != 0o700 {
		t.Errorf("the directory with the mode 700 reads %o %v", got, err)
	}
	// The test folder removes the files, which the access list of the owner allows.
	if err := (implementation{}).SetFileMode(program, 0o644); err != nil {
		t.Fatal(err)
	}
}

// A missing file has no mode, and its mode is not set.
// contract: platform.windows.file-mode.access-list-mapping
func TestAMissingFileHasNoMode(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing")
	if _, err := (implementation{}).FileMode(missing); err == nil {
		t.Error("a missing file has a mode")
	}
	if err := (implementation{}).SetFileMode(missing, 0o600); err == nil {
		t.Error("the mode of a missing file was set")
	}
}
