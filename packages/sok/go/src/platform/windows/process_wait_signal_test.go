//go:build windows

package windows_test

// Checks that a SIGINT or SIGTERM that sok receives ends sok process wait on Windows, where they are console control events: the
// Ctrl+Break event that Windows delivers to one process group of a console, and the close event that it delivers to every process
// of a console whose window closes (docs/spec/cli.md#commands). The test runs the wait in a child of this test binary that has a
// hidden console of its own and leads a process group of its own, so no event reaches the test or another process group, and a
// second child attaches to that console and sends the event.

import (
	"fmt"
	"os"
	"os/exec"
	"strconv"
	"syscall"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/tests/support"
	sys "golang.org/x/sys/windows"
)

// The role of this test binary as a child: break and close send that event to the console of the process signalTarget. The
// waiting child has the role of CheckProcessWaitEndsBySignal.
const (
	signalRole   = "SOKSAK_PROCESS_WAIT_SIGNAL_ROLE"
	signalTarget = "SOKSAK_PROCESS_WAIT_SIGNAL_TARGET"
)

var (
	kernel32             = sys.NewLazySystemDLL("kernel32.dll")
	procAttachConsole    = kernel32.NewProc("AttachConsole")
	procFreeConsole      = kernel32.NewProc("FreeConsole")
	procGetConsoleWindow = kernel32.NewProc("GetConsoleWindow")
	procPostMessageW     = sys.NewLazySystemDLL("user32.dll").NewProc("PostMessageW")
)

const wmClose = 0x0010 // WM_CLOSE

// A Ctrl+Break event and the close of the console end the wait, as SIGINT and SIGTERM. The waiting child writes a line when the
// wait began, at which point the command watches the console events and the wait has not ended; the test then sends the event and
// reads the answer of the child. The system ends a process when its handler of the close event returns, with the exit code
// STATUS_CONTROL_C_EXIT, so a child that the close ended before it answered fails the test with that exit code.
// contract: cli.process-wait.signal-ends-the-wait
func TestProcessWaitEndsByAConsoleEventOnWindows(t *testing.T) {
	if event := os.Getenv(signalRole); event != "" {
		sendToTheConsole(event)
	}
	for _, c := range []struct{ event, signal string }{{"break", "SIGINT"}, {"close", "SIGTERM"}} {
		support.CheckProcessWaitEndsBySignal(t, "TestProcessWaitEndsByAConsoleEventOnWindows", startWithAHiddenConsole,
			func(process *os.Process) error { return sendTheEvent(c.event, process.Pid) }, c.signal)
	}
}

// startWithAHiddenConsole makes the waiting child start with a console of its own, whose window does not show, as the leader of a new
// process group.
func startWithAHiddenConsole(command *exec.Cmd) {
	command.SysProcAttr = &syscall.SysProcAttr{
		CreationFlags: sys.CREATE_NEW_CONSOLE | sys.CREATE_NEW_PROCESS_GROUP,
		HideWindow:    true,
	}
}

// sendTheEvent runs this test binary without a console in the role event, which sends that event to the console of the process pid.
func sendTheEvent(event string, pid int) error {
	command := exec.Command(os.Args[0], "-test.run=^TestProcessWaitEndsByAConsoleEventOnWindows$")
	command.Env = append(os.Environ(), signalRole+"="+event, signalTarget+"="+strconv.Itoa(pid))
	command.SysProcAttr = &syscall.SysProcAttr{CreationFlags: sys.DETACHED_PROCESS}
	if output, err := command.CombinedOutput(); err != nil {
		return fmt.Errorf("the sending child of %s ended with %v: %s", event, err, output)
	}
	return nil
}

// sendToTheConsole is the sending child, which starts without a console: it attaches to the console of the waiting child and sends
// the Ctrl+Break event to its process group, or closes the window of the console.
func sendToTheConsole(event string) {
	fail := func(format string, values ...any) {
		fmt.Fprintf(os.Stderr, format+"\n", values...)
		os.Exit(2)
	}
	target, err := strconv.ParseUint(os.Getenv(signalTarget), 10, 32)
	if err != nil {
		fail("%s: %v", signalTarget, err)
	}
	if attached, _, err := procAttachConsole.Call(uintptr(target)); attached == 0 {
		fail("attach to the console of the waiting child: %v", err)
	}
	switch event {
	case "break":
		// The waiting child leads its process group, whose ID is its process ID.
		if err := sys.GenerateConsoleCtrlEvent(sys.CTRL_BREAK_EVENT, uint32(target)); err != nil {
			fail("send the Ctrl+Break event to the group of the waiting child: %v", err)
		}
	case "close":
		// default: GetConsoleWindow sets no error that GetLastError reads, so its value is the whole answer.
		window, _, _ := procGetConsoleWindow.Call()
		if window == 0 {
			fail("the console has no window")
		}
		// The sending child leaves the console first, so the close reaches only the waiting child.
		if freed, _, err := procFreeConsole.Call(); freed == 0 {
			fail("leave the console: %v", err)
		}
		if posted, _, err := procPostMessageW.Call(window, wmClose, 0, 0); posted == 0 {
			fail("close the window of the console: %v", err)
		}
	default:
		fail("%s %s is no role", signalRole, event)
	}
	os.Exit(0)
}
