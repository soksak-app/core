package sok

// `sok session` relays the JSON-RPC messages of one endpoint connection over standard input and output, one JSON object per
// line, for a program that sends many requests and holds subscriptions, such as a window check (docs/spec/cli.md#session).
// `sok diagnostics` sends one diagnostic method of a diagnostic build.

import (
	"bufio"
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/signal"
	"strings"
	"sync"
	"syscall"
)

// diagnosticMethods is true in a diagnostic build (diagnostics.go): only then does sok send a method of the prefix diagnostics.
var diagnosticMethods bool

// sessionInput is the standard input that `sok session` reads; a test replaces it.
var sessionInput io.Reader = os.Stdin

// diagnosticPrefix is the prefix of the methods that only a diagnostic build sends (docs/spec/endpoint.md#diagnostic-builds).
const diagnosticPrefix = "diagnostics."

// sessionConnected is the notification that sok writes as the first line of a session once its connection is open.
const sessionConnected = "session.connected"

// sessionLine is the part of an input line that the session checks: a request with its id and its method.
type sessionLine struct {
	ID     json.RawMessage `json:"id"`
	Method *string         `json:"method"`
}

// refusedDiagnostic is the text of the refusal of a diagnostic method by the sok of a regular build.
func refusedDiagnostic(method string) string {
	return fmt.Sprintf("%s needs a diagnostic build of sok", method)
}

// runSession relays the requests of standard input to one endpoint connection and every answer and notification of the
// connection to standard output, after the notification session.connected. The end of standard input closes the connection and ends the command with status 0; the end
// of the connection ends it with its error.
func runSession(args []string, stdout io.Writer, options Options) (err error) {
	a, err := parseAllowed(args, map[string]bool{"help": true}, map[string]bool{"config-dir": true})
	if err != nil {
		return err
	}
	if a.flags["help"] {
		_, err := fmt.Fprintln(stdout, Usage)
		return err
	}
	if len(a.positionals) > 0 {
		return usage("session takes no argument besides --config-dir")
	}
	configDir, err := configDirOf(a.values, options)
	if err != nil {
		return err
	}
	endpoint, err := ReadEndpoint(configDir)
	if err != nil {
		return err
	}
	client, err := Dial(endpoint)
	if err != nil {
		return err
	}
	// The first line tells that the connection is open and names the process that it reached, so the program sends its first
	// request after it and knows the application that answers.
	connected, err := json.Marshal(map[string]any{"jsonrpc": "2.0", "method": sessionConnected,
		"params": map[string]any{"pid": endpoint.PID, "address": endpoint.Address}})
	if err == nil {
		_, err = stdout.Write(append(connected, '\n'))
	}
	if err != nil {
		return errors.Join(err, client.Close())
	}
	var output sync.Mutex
	writeLine := func(line []byte) error {
		output.Lock()
		defer output.Unlock()
		_, err := stdout.Write(line)
		return err
	}
	// The connection, the input and a signal each end the session; the first of them gives its result.
	ended := make(chan error, 3)
	var closing sync.Once
	closed := make(chan struct{})
	closeConnection := func() error {
		var closeErr error
		closing.Do(func() {
			close(closed)
			closeErr = client.Close()
		})
		return closeErr
	}
	Go("session answers", func() {
		for {
			body, err := client.readFrame()
			if err != nil {
				select {
				case <-closed:
					// The input ended or a signal arrived, and the session closed the connection itself.
					ended <- nil
				default:
					ended <- err
				}
				return
			}
			line, err := compactLine(body)
			if err == nil {
				err = writeLine(line)
			}
			if err != nil {
				ended <- err
				return
			}
		}
	})
	Go("session requests", func() {
		ended <- relayRequests(sessionInput, client, writeLine)
	})
	signals := make(chan os.Signal, 1)
	signal.Notify(signals, syscall.SIGINT, syscall.SIGTERM)
	defer signal.Stop(signals)
	Go("session interrupt", func() {
		if _, ok := <-signals; ok {
			ended <- errSessionInterrupted
		}
	})
	result := <-ended
	closeErr := closeConnection()
	if result == nil || errors.Is(result, errSessionInterrupted) {
		return closeErr
	}
	return result
}

// errSessionInterrupted is the end of a session by SIGINT or SIGTERM, which closes the connection as the end of the input does.
var errSessionInterrupted = errors.New("session interrupted")

// relayRequests reads the lines of input and writes each request as one frame of the connection, until the input ends. A line
// is a JSON object with an id and a method; an empty line is skipped. A method of the prefix diagnostics. that a regular build
// of sok does not send is answered by sok with an error of the code -32601 and is not written to the connection.
func relayRequests(input io.Reader, client *Client, writeLine func([]byte) error) error {
	reader := bufio.NewReaderSize(input, 64*1024)
	for number := 1; ; number++ {
		line, err := reader.ReadBytes('\n')
		if len(bytes.TrimSpace(line)) > 0 {
			if relayErr := relayLine(number, line, client, writeLine); relayErr != nil {
				return relayErr
			}
		}
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return fmt.Errorf("session input: %w", err)
		}
	}
}

func relayLine(number int, line []byte, client *Client, writeLine func([]byte) error) error {
	var body bytes.Buffer
	if err := json.Compact(&body, line); err != nil {
		return fmt.Errorf("session line %d is not JSON: %w", number, err)
	}
	var request sessionLine
	if err := json.Unmarshal(body.Bytes(), &request); err != nil {
		return fmt.Errorf("session line %d is not a JSON object: %w", number, err)
	}
	if len(request.ID) == 0 || string(request.ID) == "null" {
		return fmt.Errorf("session line %d has no id", number)
	}
	if request.Method == nil || *request.Method == "" {
		return fmt.Errorf("session line %d has no method", number)
	}
	if strings.HasPrefix(*request.Method, diagnosticPrefix) && !diagnosticMethods {
		refusal, err := json.Marshal(map[string]any{"jsonrpc": "2.0", "id": request.ID,
			"error": map[string]any{"code": -32601, "message": refusedDiagnostic(*request.Method)}})
		if err != nil {
			return err
		}
		return writeLine(append(refusal, '\n'))
	}
	return client.writeFrame(body.Bytes())
}

// runDiagnostics sends one diagnostic method with the parameters of --params and prints its result as runCommand does.
func runDiagnostics(args []string, stdout io.Writer, options Options) (err error) {
	a, err := parseAllowed(args, map[string]bool{"help": true}, map[string]bool{"config-dir": true, "params": true})
	if err != nil {
		return err
	}
	if a.flags["help"] {
		_, err := fmt.Fprintln(stdout, Usage)
		return err
	}
	method, err := a.positional(0, "METHOD")
	if err != nil {
		return err
	}
	if len(a.positionals) > 1 {
		return usage("diagnostics takes one METHOD")
	}
	if !strings.HasPrefix(method, diagnosticPrefix) || method == diagnosticPrefix {
		return usage("METHOD must be a method of the prefix %s, not %s", diagnosticPrefix, method)
	}
	if !diagnosticMethods {
		return usage("%s", refusedDiagnostic(method))
	}
	var params any
	if text, ok := a.values["params"]; ok {
		var object map[string]any
		if err := json.Unmarshal([]byte(text), &object); err != nil || object == nil {
			return usage("--params must be a JSON object")
		}
		params = object
	}
	client, err := connectTo(a.values, options)
	if err != nil {
		return err
	}
	defer func() {
		if closeErr := client.Close(); closeErr != nil && err == nil {
			err = closeErr
		}
	}()
	result, err := client.Request(method, params)
	if err != nil {
		return err
	}
	out, err := indent(result)
	if err != nil {
		return err
	}
	_, err = stdout.Write(out)
	return err
}
