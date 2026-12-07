package tests

// Checks `sok session` and `sok diagnostics` (docs/spec/cli.md#session) over real pipes of the built sok, with the case player as the
// endpoint. The session writes the send steps of the case as lines and reads the reply and notify steps of the case as lines.

import (
	"bufio"
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"os"
	"os/exec"
	"reflect"
	"strings"
	"testing"
)

// sokSession is one `sok session` process of a test.
type sokSession struct {
	t      *testing.T
	cmd    *exec.Cmd
	stdin  io.WriteCloser
	lines  *bufio.Scanner
	stderr bytes.Buffer
}

func startSokSession(t *testing.T, configDir string) *sokSession {
	t.Helper()
	cmd := exec.Command(builtSok(t), "session", "--config-dir", configDir)
	cmd.Env = environment()
	s := &sokSession{t: t, cmd: cmd}
	cmd.Stderr = &s.stderr
	stdin, err := cmd.StdinPipe()
	if err != nil {
		t.Fatal(err)
	}
	stdout, err := cmd.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	s.stdin = stdin
	s.lines = bufio.NewScanner(stdout)
	s.lines.Buffer(make([]byte, 1<<20), 64<<20)
	t.Cleanup(func() {
		stdin.Close()
		cmd.Wait()
	})
	// The first line tells that the connection is open and names the process of endpoint.json, which the case player writes with
	// the pid of the test process.
	connected, ok := s.read().(map[string]any)
	params, _ := connected["params"].(map[string]any)
	if !ok || connected["method"] != "session.connected" || connected["id"] != nil || params["pid"] != float64(os.Getpid()) ||
		params["address"] == "" {
		t.Fatalf("the first line of sok session is %v, not session.connected with the pid %d", connected, os.Getpid())
	}
	return s
}

func (s *sokSession) write(line string) {
	s.t.Helper()
	if _, err := io.WriteString(s.stdin, line+"\n"); err != nil {
		s.t.Fatalf("writing to sok session: %v", err)
	}
}

// read returns the next line of the standard output decoded. The read ends with the line or with the end of the output.
func (s *sokSession) read() any {
	s.t.Helper()
	if !s.lines.Scan() {
		s.t.Fatalf("sok session ended its output (%v); standard error: %q", s.lines.Err(), s.stderr.String())
	}
	var value any
	if err := json.Unmarshal(s.lines.Bytes(), &value); err != nil {
		s.t.Fatalf("sok session wrote a line that is no JSON value: %q", s.lines.Text())
	}
	return value
}

// end closes the standard input and returns the exit status of sok.
func (s *sokSession) end() int {
	s.t.Helper()
	s.stdin.Close()
	for s.lines.Scan() {
		s.t.Errorf("sok session wrote the line %q after the case", s.lines.Text())
	}
	err := s.cmd.Wait()
	var exit *exec.ExitError
	if errors.As(err, &exit) {
		return exit.ExitCode()
	}
	if err != nil {
		s.t.Fatal(err)
	}
	return 0
}

// caseLines returns the lines that the client of the case sends and the values of the lines that the host sends, in order.
func caseLines(t *testing.T, p *casePlayer) ([]string, []any) {
	t.Helper()
	var sends []string
	var answers []any
	for _, step := range p.steps {
		if step.kind != "send" && step.kind != "reply" && step.kind != "notify" {
			continue
		}
		var buffer bytes.Buffer
		if err := writeValue(&buffer, p.bind(step.value)); err != nil {
			t.Fatal(err)
		}
		if step.kind == "send" {
			sends = append(sends, buffer.String())
			continue
		}
		var value any
		if err := json.Unmarshal(buffer.Bytes(), &value); err != nil {
			t.Fatal(err)
		}
		answers = append(answers, value)
	}
	return sends, answers
}

// contract: cli.session.relays-requests-and-answers
func TestTheSessionRelaysTheRequestsAndTheAnswersOfOneConnection(t *testing.T) {
	p := playCase(t, "sok-session-relay")
	sends, answers := caseLines(t, p)
	s := startSokSession(t, p.configDir)
	for _, line := range sends {
		s.write(line)
	}
	for n, want := range answers {
		if got := s.read(); !reflect.DeepEqual(got, want) {
			t.Fatalf("line %d of sok session = %v, the case states %v", n+1, got, want)
		}
	}
	if code := s.end(); code != 0 || s.stderr.Len() != 0 {
		t.Fatalf("sok session ended with status %d and standard error %q after its input ended", code, s.stderr.String())
	}
	if count := p.connectionCount(); count != 1 {
		t.Fatalf("sok session opened %d connections", count)
	}
}

// contract: cli.session.rejects-a-malformed-line
func TestAMalformedLineEndsTheSession(t *testing.T) {
	for _, c := range []struct{ line, reason string }{
		{"not json", "session line 2 is not JSON"},
		{`[1]`, "session line 2 is not a JSON object"},
		{`{"jsonrpc":"2.0","method":"windows.list"}`, "session line 2 has no id"},
		{`{"jsonrpc":"2.0","id":null,"method":"windows.list"}`, "session line 2 has no id"},
		{`{"jsonrpc":"2.0","id":2}`, "session line 2 has no method"},
	} {
		t.Run(c.line, func(t *testing.T) {
			p := playCase(t, "no-request")
			s := startSokSession(t, p.configDir)
			s.write("")
			s.write(c.line)
			code := s.end()
			if code != 1 || !strings.HasPrefix(s.stderr.String(), "sok: "+c.reason) {
				t.Fatalf("sok session ended with status %d and standard error %q, want status 1 and %q", code, s.stderr.String(), c.reason)
			}
			if methods := p.methods(); len(methods) != 0 {
				t.Fatalf("sok session sent %v", methods)
			}
		})
	}
}
