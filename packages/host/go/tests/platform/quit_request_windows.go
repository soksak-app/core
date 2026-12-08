package platform

import (
	"fmt"
	"os"
	"os/exec"
	"syscall"

	sys "golang.org/x/sys/windows"
)

// PrepareQuitRequest prepares command, a child application that a test starts, for RequestQuit: the child leads a process group of
// its own, so the console control event that RequestQuit generates reaches only that group and not the test.
func PrepareQuitRequest(command *exec.Cmd) {
	if command.SysProcAttr == nil {
		command.SysProcAttr = &syscall.SysProcAttr{}
	}
	command.SysProcAttr.CreationFlags |= sys.CREATE_NEW_PROCESS_GROUP
}

// RequestQuit asks the running application process, which PrepareQuitRequest made the leader of its process group, to quit as
// Windows asks a console program: with a Ctrl+Break event of the console to its group, which the host receives as a termination
// signal (docs/spec/host-contract.md, platform.windows.termination.first-console-event-requests-the-quit).
func RequestQuit(process *os.Process) error {
	if err := sys.GenerateConsoleCtrlEvent(sys.CTRL_BREAK_EVENT, uint32(process.Pid)); err != nil {
		return fmt.Errorf("the Ctrl+Break event to the process group %d: %w", process.Pid, err)
	}
	return nil
}

// QuitRequestSignal is the number of the signal that the Go runtime delivers for the Ctrl+Break event of RequestQuit: SIGINT.
const QuitRequestSignal = int(syscall.SIGINT)

// statusControlCExit is STATUS_CONTROL_C_EXIT, the exit status of a process that the default handler of a console control event
// ended.
const statusControlCExit = 0xC000013A

// EndedByQuitRequest reports whether the process ended by the default handler of the console control event of RequestQuit.
func EndedByQuitRequest(state *os.ProcessState) bool {
	return uint32(state.ExitCode()) == statusControlCExit
}
