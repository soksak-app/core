package host

import (
	"bufio"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"

	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// programChildRole is the variable that makes this test binary the program of a program run, so the checks of a run start one
// program on every system in place of the programs of Unix (/bin/sh, /bin/cat, /bin/sleep). Its value names the role:
//
//   - say:<text> writes the text and a line end to standard output;
//   - arguments writes each argument after the first on a line of standard output;
//   - exit-reply writes "ok" to standard output and "warn" to standard error, each on a line, and exits with 3;
//   - directory writes the working directory and a line end;
//   - copy copies standard input to standard output;
//   - zeros writes 1048577 zero bytes, one byte beyond the bound of an output;
//   - cut-character writes 1048575 bytes "a" and the two bytes of "é", so the bound cuts the character;
//   - not-utf8 writes the byte 0xff to standard error;
//   - environment writes each variable of its environment on a line;
//   - sleeper sleeps until it is killed;
//   - group starts a sleeper that holds standard output, writes "started" and waits for it.
const programChildRole = "SOKSAK_TEST_PROGRAM_CHILD"

// runProgramChild is the body of the test binary in a program child role; it answers the exit code.
func runProgramChild(role string) int {
	if text, ok := strings.CutPrefix(role, "say:"); ok {
		fmt.Println(text)
		return 0
	}
	switch role {
	case "arguments":
		for _, argument := range os.Args[1:] {
			fmt.Println(argument)
		}
	case "exit-reply":
		fmt.Println("ok")
		fmt.Fprintln(os.Stderr, "warn")
		return 3
	case "directory":
		directory, err := os.Getwd()
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 2
		}
		fmt.Println(directory)
	case "copy":
		if _, err := io.Copy(os.Stdout, os.Stdin); err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 2
		}
	case "zeros":
		return writeChildOutput(os.Stdout, make([]byte, programOutputMaxBytes+1))
	case "cut-character":
		return writeChildOutput(os.Stdout, append([]byte(strings.Repeat("a", programOutputMaxBytes-1)), "é"...))
	case "not-utf8":
		return writeChildOutput(os.Stderr, []byte{0xff})
	case "environment":
		for _, entry := range os.Environ() {
			fmt.Println(entry)
		}
	case "sleeper":
		time.Sleep(time.Hour)
	case "group":
		self, err := os.Executable()
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 2
		}
		sleeper := exec.Command(self)
		sleeper.Env = append(os.Environ(), programChildRole+"=sleeper")
		sleeper.Stdout = os.Stdout
		if err := sleeper.Start(); err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 2
		}
		fmt.Println("started")
		if err := sleeper.Wait(); err != nil {
			fmt.Fprintln(os.Stderr, err)
			return 2
		}
	default:
		fmt.Fprintf(os.Stderr, "unknown program child role %q\n", role)
		return 2
	}
	return 0
}

// writeChildOutput writes the bytes to the output and answers the exit code of the write.
func writeChildOutput(output *os.File, bytes []byte) int {
	writer := bufio.NewWriter(output)
	if _, err := writer.Write(bytes); err != nil {
		return 2
	}
	if err := writer.Flush(); err != nil {
		return 2
	}
	return 0
}

// childProgram is the path of this test binary, the program of each program child role.
func childProgram(t *testing.T) string {
	t.Helper()
	self, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	return self
}

// childEnvironment is the environment of a run of a program child in the role, after the entries.
func childEnvironment(role string, entries ...string) []string {
	return append(append([]string{}, entries...), programChildRole+"="+role)
}

// programFile is the file name under which a folder holds the program name on the system of the test: the name on macOS and
// Linux, and the name with the extension .exe on Windows, which the lookup of a bare name finds through PATHEXT.
func programFile(t *testing.T, name string) string {
	t.Helper()
	system, err := sokplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	return system.ProgramFile(name)
}

// placeChildProgram places this test binary at name in folder, creating the folders, so a run of that file is a program child:
// a hard link of the binary, or a copy where the folder is on another volume. It answers the path of the file.
func placeChildProgram(t *testing.T, folder, name string) string {
	t.Helper()
	path := filepath.Join(folder, filepath.FromSlash(name))
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	self := childProgram(t)
	if err := os.Link(self, path); err == nil {
		return path
	}
	source, err := os.Open(self)
	if err != nil {
		t.Fatal(err)
	}
	defer source.Close()
	target, err := os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o755)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := io.Copy(target, source); err != nil {
		target.Close()
		t.Fatal(err)
	}
	if err := target.Close(); err != nil {
		t.Fatal(err)
	}
	return path
}
