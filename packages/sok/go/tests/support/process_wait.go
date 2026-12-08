package support

import (
	"bufio"
	"bytes"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"strings"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// RunProcessWait runs the declared CLI command with the current platform implementation.
func RunProcessWait(args ...string) (int, string, string) {
	var stdout, stderr bytes.Buffer
	code := sok.Run(args, &stdout, &stderr, sok.Options{
		Identifier:  "com.soksak.test",
		CoreVersion: "0.0.21",
	})
	return code, stdout.String(), stderr.String()
}

// processWaitChild marks the run of a test binary as the child of CheckProcessWaitEndsBySignal, which runs the command process
// wait 1234 with a wait that does not end.
const processWaitChild = "SOK_TEST_PROCESS_WAIT_CHILD"

// waitBegan is the line that the child writes to its standard output when the wait of the platform began.
const waitBegan = "wait began"

// blockingWaitPlatform is the platform of the child: its wait writes waitBegan and then reads the standard input, which the check
// never writes, so the wait ends only with the process.
type blockingWaitPlatform struct {
	platform.Platform
}

func (blockingWaitPlatform) WaitProcessEnd(int) error {
	fmt.Println(waitBegan)
	_, err := io.Copy(io.Discard, os.Stdin)
	return err
}

// CheckProcessWaitEndsBySignal checks that a signal that sok receives while the platform waits ends the wait
// (docs/spec/cli.md#commands). The test binary runs test again as a child that runs process wait 1234 on a platform whose
// wait does not end; when the child reports that the wait began, send sends the signal named name to the child, prepared
// by prepare before its start. The child exits 1 with no standard output after the line of the wait and names the signal.
func CheckProcessWaitEndsBySignal(t *testing.T, test string, prepare func(*exec.Cmd), send func(*os.Process) error, name string) {
	t.Helper()
	if os.Getenv(processWaitChild) != "" {
		previous, err := platform.Current()
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(2)
		}
		platform.Register(blockingWaitPlatform{Platform: previous})
		os.Exit(sok.Run([]string{"process", "wait", "1234"}, os.Stdout, os.Stderr,
			sok.Options{Identifier: "com.soksak.test", CoreVersion: "0.0.21"}))
	}
	command := exec.Command(os.Args[0], "-test.run=^"+test+"$")
	command.Env = append(os.Environ(), processWaitChild+"=1")
	prepare(command)
	hold, held, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	defer held.Close()
	command.Stdin = hold
	output, err := command.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	var stderr bytes.Buffer
	command.Stderr = &stderr
	if err := command.Start(); err != nil {
		t.Fatal(err)
	}
	hold.Close()
	lines := bufio.NewReader(output)
	// A child whose wait never begins leaves the test to the limit of its runner, which reports the stall.
	if line, err := lines.ReadString('\n'); err != nil || strings.TrimRight(line, "\r\n") != waitBegan {
		command.Process.Kill()
		command.Wait()
		t.Fatalf("the child wrote %q (%v) before its wait, stderr %q", line, err, stderr.String())
	}
	if err := send(command.Process); err != nil {
		command.Process.Kill()
		command.Wait()
		t.Fatal(err)
	}
	rest, readErr := io.ReadAll(lines)
	err = command.Wait()
	var exited *exec.ExitError
	if readErr != nil || !errors.As(err, &exited) || exited.ExitCode() != 1 {
		t.Fatalf("the child ended with %v (read %v), want exit status 1; stderr %q", err, readErr, stderr.String())
	}
	want := "process 1234 wait was interrupted by " + name
	if len(rest) != 0 || !strings.Contains(stderr.String(), want) {
		t.Fatalf("interrupted wait wrote stdout %q stderr %q, want no output and %q", rest, stderr.String(), want)
	}
}
