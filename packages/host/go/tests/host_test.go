// The start of the host removes the variables of an agent before it starts any process
// (docs/spec/cli.md#the-window-of-an-agent). The start of the host runs on the main thread, so the test runs it in a child of the
// same binary, which TestMain starts.
package host_test

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// agentVariablesStart is the environment variable that names the configuration folder of a child that runs the start of the host and
// then starts a process.
const agentVariablesStart = "SOKSAK_AGENT_VARIABLES_START"

// The child inherits SOKSAK_CONFIG_DIR of another application, runs the start of the host and then starts a process, as the host
// starts the sok of an application update or a sidecar; that process does not hold the variable.
// contract: host.environment.removes-the-agent-variable
func TestTheStartRemovesTheAgentVariableBeforeItStartsAProcess(t *testing.T) {
	directory := t.TempDir()
	command := exec.Command(os.Args[0])
	// The start makes the socket folder `soksak` in the temporary folder of the child and keeps it, so the child gets a folder of the test.
	command.Env = append(os.Environ(), agentVariablesStart+"="+directory, "TMPDIR="+support.SocketParent(t),
		"SOKSAK_CONFIG_DIR=/other/config")
	output, err := command.Output()
	if err == nil && string(output) == "SOKSAK_CONFIG_DIR: absent\n" {
		return
	}
	// The start moves the standard error of the child to the files of its logs folder.
	files, failure := filepath.Glob(filepath.Join(directory, "logs", "host-*.[sc]*"))
	if failure != nil {
		t.Fatal(failure)
	}
	for _, file := range files {
		text, failure := os.ReadFile(file)
		if failure != nil {
			t.Fatal(failure)
		}
		t.Logf("%s: %s", filepath.Base(file), text)
	}
	t.Fatalf("child ended with %v, output %q, want the variable absent", err, output)
}

// environmentAfterTheStart runs the start of the host, then starts this test binary as a process that prints SOKSAK_CONFIG_DIR with
// its value or `absent`. The start of the host runs on the main thread, so TestMain calls it.
func environmentAfterTheStart(directory string) {
	session, err := host.Prepare(quitFramework{quit: make(chan struct{})}, startAssets(), host.Options{ConfigDir: directory})
	if err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	defer session.End()
	command := exec.Command(os.Args[0])
	command.Env = append(os.Environ(), printVariableRole+"=SOKSAK_CONFIG_DIR")
	value, err := command.Output()
	if err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	fmt.Print(string(value))
}

// printVariableRole is the environment variable that makes this test binary a process that prints the variable that it names.
const printVariableRole = "SOKSAK_TEST_PRINT_VARIABLE"

// printVariable prints the variable name of the environment of this process with its value, or `absent` when it holds none.
func printVariable(name string) {
	if value, ok := os.LookupEnv(name); ok {
		fmt.Printf("%s: %s\n", name, value)
	} else {
		fmt.Printf("%s: absent\n", name)
	}
}
