package pagewire

// The call lines of the windowed page-wire producer (docs/spec/cases/page-wire/README.md#producer-runs). The child process writes each
// page call that it replays as one line `call <json>` on its standard output, in the order of the calls. The object holds the name of
// the call, its payload when the page sent one, its cids when the page passed them, and the reply of the host as `reply` with either
// `result` or `error`.

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"testing"
	"time"
)

// pageWireCallsHelper selects the child process that writes two call lines.
const pageWireCallsHelper = "SOKSAK_PAGE_WIRE_CALLS"

// pageWireCallLimit bounds the wait for the call lines of the child, so a child that writes none fails the check.
const pageWireCallLimit = 10 * time.Second

// runPageWireCallsHelper is the child process of the call check. It writes the two calls of the check as call lines.
func runPageWireCallsHelper() {
	calls := []pageWireCallLine{
		{Name: "settings.read", Payload: json.RawMessage(`{"key":"font"}`), Reply: pageWireReply{Result: json.RawMessage(`14`)}},
		{Name: "settings.write", Payload: json.RawMessage(`{"key":"font","value":16}`), Cids: []string{"c1"}, Reply: pageWireReply{Error: strPointer("the settings file is read-only")}},
	}
	for _, call := range calls {
		line, err := encodePageWireCallLine(call)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		fmt.Fprintln(os.Stdout, line)
	}
}

func strPointer(text string) *string { return &text }

// TestPageWireCallLineEncodesTheCallAndItsReply checks the line of one call with its payload, cids and a result reply.
func TestPageWireCallLineEncodesTheCallAndItsReply(t *testing.T) {
	line, err := encodePageWireCallLine(pageWireCallLine{
		Name:    "settings.read",
		Payload: json.RawMessage(`{"key":"font"}`),
		Cids:    []string{"c1"},
		Reply:   pageWireReply{Result: json.RawMessage(`42`)},
	})
	if err != nil {
		t.Fatal(err)
	}
	want := `call {"name":"settings.read","payload":{"key":"font"},"cids":["c1"],"reply":{"result":42}}`
	if line != want {
		t.Fatalf("the call line is %s, want %s", line, want)
	}
}

// TestPageWireCallLineRefusesALineThatIsNotACallWithItsReply checks that each malformed call line fails with an error.
func TestPageWireCallLineRefusesALineThatIsNotACallWithItsReply(t *testing.T) {
	lines := map[string]string{
		"without the prefix":     `settings.read {"name":"settings.read","reply":{"result":1}}`,
		"without a reply":        `call {"name":"settings.read"}`,
		"with both replies":      `call {"name":"settings.read","reply":{"result":1,"error":"x"}}`,
		"without a name":         `call {"name":"","reply":{"result":1}}`,
		"with an unknown member": `call {"name":"settings.read","reply":{"result":1},"extra":true}`,
		"with trailing data":     `call {"name":"settings.read","reply":{"result":1}} {}`,
	}
	for label, line := range lines {
		if _, err := decodePageWireCallLine(line); err == nil {
			t.Errorf("the call line %s is accepted: %s", label, line)
		}
	}
}

// TestPageWireCallsReachTheParentInOrder starts the child, reads its call lines in order and checks each decoded call.
func TestPageWireCallsReachTheParentInOrder(t *testing.T) {
	child := exec.Command(os.Args[0])
	child.Env = append(os.Environ(), pageWireCallsHelper+"=1")
	child.Stderr = os.Stderr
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
	type result struct {
		call pageWireCallLine
		err  error
	}
	calls := make(chan result)
	go func() {
		defer close(calls)
		scanner := bufio.NewScanner(output)
		for scanner.Scan() {
			call, err := decodePageWireCallLine(scanner.Text())
			calls <- result{call: call, err: err}
		}
	}()
	wantNames := []string{"settings.read", "settings.write"}
	for _, want := range wantNames {
		select {
		case got, ok := <-calls:
			if !ok {
				t.Fatalf("the child ended before the call %q", want)
			}
			if got.err != nil {
				t.Fatal(got.err)
			}
			if got.call.Name != want {
				t.Fatalf("the call %q arrived where %q was expected", got.call.Name, want)
			}
		case <-time.After(pageWireCallLimit):
			t.Fatalf("the child wrote no call %q within %v", want, pageWireCallLimit)
		}
	}
	if err := child.Wait(); err != nil {
		t.Fatalf("the child ended with %v", err)
	}
}

// TestMain runs the child process of the call check: the test binary started with pageWireCallsHelper set writes its call lines.
func TestMain(m *testing.M) {
	if os.Getenv(pageWireCallsHelper) == "1" {
		runPageWireCallsHelper()
		os.Exit(0)
	}
	os.Exit(m.Run())
}
