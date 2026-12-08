//go:build windows

package windows

import (
	"errors"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"unicode/utf16"

	sok "github.com/soksak-app/core/packages/sok/go/src"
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

// contract: platform.windows.sidecar.declared-executable-is-its-exe-file
func TestADeclaredExecutableStartsItsExeFile(t *testing.T) {
	folder := t.TempDir()
	program, err := os.ReadFile(os.Args[0])
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(folder, "declared.exe"), program, 0o755); err != nil {
		t.Fatal(err)
	}
	declared := filepath.Join(folder, "declared")
	file := (windows{}).ProgramFile(declared)
	if file != declared+".exe" {
		t.Fatalf("the program file of %s is %s, want the .exe file", declared, file)
	}
	// The copy of this test program runs no test and ends with exit status 0.
	if output, err := exec.Command(file, "-test.run=^$").CombinedOutput(); err != nil {
		t.Fatalf("start %s: %v: %s", file, err, output)
	}
}

// contract: platform.windows.sidecar.declared-executable-is-its-exe-file
func TestADeclaredExecutableDoesNotStartABatchFileOfItsName(t *testing.T) {
	folder := t.TempDir()
	if err := os.WriteFile(filepath.Join(folder, "declared.cmd"), []byte("@echo running\r\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	command := exec.Command((windows{}).ProgramFile(filepath.Join(folder, "declared")))
	err := command.Start()
	if err == nil {
		ended := command.Process.Kill()
		t.Fatalf("the batch file started (end: %v, wait: %v), want no start", ended, command.Wait())
	}
	if !errors.Is(err, fs.ErrNotExist) {
		t.Fatalf("the start failed with %v, want a missing declared.exe", err)
	}
}

// contract: platform.windows.file-url.drive-path
func TestTheFileURLOfWindowsNamesAPathOnADriveLetter(t *testing.T) {
	system := windows{}
	for path, want := range map[string]string{`C:\a b\x`: "/C:/a b/x", `d:\`: "/d:/", `C:/a/x`: "/C:/a/x"} {
		if got, err := system.URLPath(path); err != nil || got != want {
			t.Fatalf("URLPath(%q) = %q, %v; want %q", path, got, err, want)
		}
	}
	for urlPath, want := range map[string]string{"/C:/a b/x": `C:\a b\x`, "/d:/": `d:\`} {
		if got, err := system.LocalPath(urlPath); err != nil || got != want {
			t.Fatalf("LocalPath(%q) = %q, %v; want %q", urlPath, got, err, want)
		}
	}
	for _, urlPath := range []string{"/srv/a", "/C:", "/C:a", "//server/share/a", "/1:/a", "C:/a"} {
		if got, err := system.LocalPath(urlPath); err == nil || err.Error() != "url names no path on a drive letter" {
			t.Fatalf("LocalPath(%q) = %q, %v; want the refusal of a path without a drive letter", urlPath, got, err)
		}
	}
	for _, path := range []string{`\\server\share\a`, `\\?\C:\a`, `C:a`, `a\b`} {
		want := path + ": a file: URL names only a path on a drive letter"
		if got, err := system.URLPath(path); err == nil || err.Error() != want {
			t.Fatalf("URLPath(%q) = %q, %v; want %q", path, got, err, want)
		}
	}
}

// The judgement with which sok mcp install refuses the registered sok. Windows has no read-only volume on every system, so the
// volume query of the platform answers the flags of the volume of the sok with FILE_READ_ONLY_VOLUME, the flag of a volume that is
// mounted read-only; the real query accepts the volume of the temporary folder of the test.
// contract: cli.setup.refuses-a-read-only-volume
func TestSetupRefusesASokOnAReadOnlyVolume(t *testing.T) {
	executable := filepath.Join(t.TempDir(), "sok.exe")
	if err := os.WriteFile(executable, nil, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := sok.RequireWritableVolume(executable); err != nil {
		t.Fatalf("writable volume: %v", err)
	}
	saved := volumeInformation
	t.Cleanup(func() { volumeInformation = saved })
	volumeInformation = func(root *uint16, name *uint16, nameSize uint32, serial *uint32, length *uint32, flags *uint32,
		system *uint16, systemSize uint32) error {
		if err := saved(root, name, nameSize, serial, length, flags, system, systemSize); err != nil {
			return err
		}
		*flags |= sys.FILE_READ_ONLY_VOLUME
		return nil
	}
	want := executable + " is on a read-only volume; move the application to a folder such as /Applications and start it again"
	if err := sok.RequireWritableVolume(executable); err == nil || err.Error() != want {
		t.Fatalf("read-only volume: %v, want %q", err, want)
	}
}
