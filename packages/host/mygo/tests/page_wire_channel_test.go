package adapter_test

// The control channel of the windowed page-wire producer (docs/spec/cases/page-wire/README.md#producer-runs). The test process starts a
// child process of this test binary and writes one notice per line to its standard input, `notice <event>`. The child answers each line
// with the acknowledgement `ack <event>` on its standard output, in the order of the lines, and ends when its standard input ends.

import (
	"bufio"
	"fmt"
	"os"
	"os/exec"
	"strings"
	"testing"
	"time"
)

// pageWireChannelHelper selects the child process of the channel check.
const pageWireChannelHelper = "SOKSAK_PAGE_WIRE_CHANNEL"

// channelAcknowledgementLimit bounds the wait for one acknowledgement, so a child that answers nothing fails the check.
const channelAcknowledgementLimit = 10 * time.Second

func init() { helpers[pageWireChannelHelper] = runPageWireChannelHelper }

// runPageWireChannelHelper is the child process of the channel check. It answers each line `notice <event>` with `ack <event>` and refuses
// any other line, so a line that the parent did not write as a notice ends the child with an error.
func runPageWireChannelHelper() {
	scanner := bufio.NewScanner(os.Stdin)
	for scanner.Scan() {
		event, isNotice := strings.CutPrefix(scanner.Text(), "notice ")
		if !isNotice || event == "" {
			fmt.Fprintf(os.Stderr, "the channel refuses the line %q: it must be notice <event>\n", scanner.Text())
			os.Exit(1)
		}
		fmt.Fprintf(os.Stdout, "ack %s\n", event)
	}
	if err := scanner.Err(); err != nil {
		fmt.Fprintln(os.Stderr, "the channel cannot read its input:", err)
		os.Exit(1)
	}
}

// TestPageWireChannelAcknowledgesEachNotice starts the child process, sends one notice and checks its acknowledgement, then ends the
// child by closing its standard input and checks that it exits.
// contract: page-wire.notice.is-acknowledged-by-its-channel
func TestPageWireChannelAcknowledgesEachNotice(t *testing.T) {
	child := exec.Command(os.Args[0])
	child.Env = append(os.Environ(), pageWireChannelHelper+"=1")
	child.Stderr = os.Stderr
	input, err := child.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	output, err := child.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	// A child that is still running when the check fails is ended here, so no process of the check remains.
	t.Cleanup(func() {
		_ = child.Process.Kill()
		_ = child.Wait()
	})
	lines := make(chan string)
	go func() {
		defer close(lines)
		scanner := bufio.NewScanner(output)
		for scanner.Scan() {
			lines <- scanner.Text()
		}
	}()
	if _, err := fmt.Fprintln(input, "notice workspace-changed"); err != nil {
		t.Fatal(err)
	}
	select {
	case line, ok := <-lines:
		if !ok || line != "ack workspace-changed" {
			t.Fatalf("the child answered %q, want %q", line, "ack workspace-changed")
		}
	case <-time.After(channelAcknowledgementLimit):
		t.Fatalf("the child acknowledged no notice within %v", channelAcknowledgementLimit)
	}
	if err := input.Close(); err != nil {
		t.Fatal(err)
	}
	if err := child.Wait(); err != nil {
		t.Fatalf("the child ended with %v after its input ended", err)
	}
}
