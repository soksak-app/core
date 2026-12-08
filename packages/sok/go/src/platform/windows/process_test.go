//go:build windows

package windows

import (
	"bufio"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"strings"
	"syscall"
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

// replacementRole names the part that the test binary plays in the check of the replacement of a process: "replacing" replaces
// itself with the test binary in the part "replaced", which prints a line, waits for an interrupt and then exits with 7.
const replacementRole = "SOK_TEST_REPLACEMENT_ROLE"

// contract: platform.windows.replacement-waits-for-the-child
func TestTheReplacementWaitsForTheChildThatTakesTheInterrupt(t *testing.T) {
	const test = "-test.run=^TestTheReplacementWaitsForTheChildThatTakesTheInterrupt$"
	switch os.Getenv(replacementRole) {
	case "replacing":
		err := windows{}.ReplaceProcess(os.Args[0], []string{os.Args[0], test}, append(os.Environ(), replacementRole+"=replaced"))
		fmt.Fprintln(os.Stderr, err)
		os.Exit(3)
	case "replaced":
		interrupts := make(chan os.Signal, 1)
		signal.Notify(interrupts, os.Interrupt)
		fmt.Println("waiting")
		<-interrupts
		os.Exit(7)
	}
	// The replacing process leads a new process group, to which the Ctrl+Break event goes; its child joins that group.
	command := exec.Command(os.Args[0], test)
	command.Env = append(os.Environ(), replacementRole+"=replacing")
	command.SysProcAttr = &syscall.SysProcAttr{CreationFlags: sys.CREATE_NEW_PROCESS_GROUP}
	var stderr strings.Builder
	command.Stderr = &stderr
	output, err := command.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := command.Start(); err != nil {
		t.Fatal(err)
	}
	// A child whose wait never begins leaves the test to the limit of its runner, which reports the stall.
	if line, err := bufio.NewReader(output).ReadString('\n'); err != nil || strings.TrimRight(line, "\r\n") != "waiting" {
		command.Process.Kill()
		command.Wait()
		t.Fatalf("the replaced process wrote %q (%v), stderr %q", line, err, stderr.String())
	}
	if err := sys.GenerateConsoleCtrlEvent(sys.CTRL_BREAK_EVENT, uint32(command.Process.Pid)); err != nil {
		command.Process.Kill()
		command.Wait()
		t.Fatal(err)
	}
	// The replacing process ends only after its child, with the exit code of the child.
	err = command.Wait()
	var exited *exec.ExitError
	if !errors.As(err, &exited) || exited.ExitCode() != 7 {
		t.Fatalf("the replacing process ended with %v, want the exit code 7 of its child; stderr %q", err, stderr.String())
	}
}
