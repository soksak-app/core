package main

// Checks the start of the Wails application (main.go): an invalid argument ends the process with status 2 and its error on the
// standard error before a window opens (docs/spec/hosts.md#application-arguments).

import (
	"bytes"
	"errors"
	"os"
	"os/exec"
	"strings"
	"testing"
)

// mainChild selects the child process of this test binary that runs main with the arguments after "--"; its value is unused.
const mainChild = "SOKSAK_WAILSV3_MAIN_CHILD"

func TestMain(m *testing.M) {
	if _, child := os.LookupEnv(mainChild); child {
		for index, arg := range os.Args {
			if arg == "--" {
				os.Args = append([]string{os.Args[0]}, os.Args[index+1:]...)
				break
			}
		}
		main()
		return
	}
	os.Exit(m.Run())
}

// An argument that the application does not know ends main with status 2 and the error that names the argument.
func TestAnUnknownArgumentEndsTheApplicationWithStatusTwo(t *testing.T) {
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	command := exec.Command(executable, "--", "--no-such-argument")
	command.Env = append(os.Environ(), mainChild+"=1")
	var standardError bytes.Buffer
	command.Stderr = &standardError
	err = command.Run()
	var exit *exec.ExitError
	if !errors.As(err, &exit) || exit.ExitCode() != 2 {
		t.Fatalf("the application ended with %v and wrote %q, want status 2", err, standardError.String())
	}
	if text := strings.TrimSpace(standardError.String()); text != "unknown argument --no-such-argument" {
		t.Fatalf("the application wrote %q, want the error that names the argument", text)
	}
}
