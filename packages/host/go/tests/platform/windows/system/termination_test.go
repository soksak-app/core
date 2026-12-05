//go:build windows

// Termination tests on Windows. A console control event reaches every process of its process group, so it is checked in a child
// process of its own group.
package system_test

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"syscall"
	"testing"

	sys "golang.org/x/sys/windows"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// terminationChild is the environment variable that tells that the process is the child.
const terminationChild = "SOKSAK_TERMINATION_CHILD"

// statusControlCExit is the exit code of a process that the default handler of a console control event ends (STATUS_CONTROL_C_EXIT).
const statusControlCExit = 0xC000013A

// contract: termination.signal.first-requests-quit-second-ends-process
func TestTerminationEventRequestsQuitOnceAndTheNextEndsTheProcess(t *testing.T) {
	if os.Getenv(terminationChild) != "" {
		terminate()
		return
	}
	command := exec.Command(os.Args[0], "-test.run=^TestTerminationEventRequestsQuitOnceAndTheNextEndsTheProcess$")
	command.Env = append(os.Environ(), terminationChild+"=1")
	// The child is the leader of a group of its own, so the events that it generates reach only that group.
	command.SysProcAttr = &syscall.SysProcAttr{CreationFlags: sys.CREATE_NEW_PROCESS_GROUP}
	stdin, err := command.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	defer stdin.Close()
	output, err := command.Output()
	var exit *exec.ExitError
	if !errors.As(err, &exit) {
		t.Fatalf("child ended with %v, output %q", err, output)
	}
	if uint32(exit.ExitCode()) != statusControlCExit || string(output) != "quit requested\n" {
		t.Fatalf("child exit code %#x, output %q", uint32(exit.ExitCode()), output)
	}
}

// terminate receives the break event of the console twice. The first one calls quit and the second one ends the process.
func terminate() {
	quit := make(chan struct{})
	if err := host.OnTermination(&host.Quit{}, func() { close(quit) }); err != nil {
		fmt.Println(err)
		os.Exit(2)
	}
	breakGroup := func() {
		if err := sys.GenerateConsoleCtrlEvent(sys.CTRL_BREAK_EVENT, uint32(os.Getpid())); err != nil {
			fmt.Println(err)
			os.Exit(2)
		}
	}
	breakGroup()
	<-quit
	fmt.Println("quit requested")
	breakGroup()
	os.Stdin.Read(make([]byte, 1))
	fmt.Println("the second event did not end the process")
	os.Exit(3)
}
