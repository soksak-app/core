package sok

import (
	"encoding/binary"
	"encoding/json"
	"errors"
	"io"
	"net"
	"os"
	"path/filepath"
	"strconv"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
	supportplatform "github.com/soksak-app/core/packages/sok/go/tests/support/platform"
	// The test support registers the implementation of the operating system that runs the tests.
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/linux"
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/windows"
)

// endpointTransport is the transport of endpoint.json that this system connects to, and the name of its connections.
func endpointTransport(t *testing.T) (string, string) {
	t.Helper()
	current, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	return current.EndpointTransport()
}

func writeEndpointFile(t *testing.T, dir, text string) string {
	t.Helper()
	file := filepath.Join(dir, "endpoint.json")
	if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	return file
}

// endpoint.json names the socket and the process of a running application; a missing file names no running application, and
// a file without an address, with another transport or that is not JSON is refused with its path.
// contract: cli.endpoint.file-names-a-running-application
func TestTheEndpointFileNamesARunningApplicationOrIsRefused(t *testing.T) {
	dir := t.TempDir()
	file := filepath.Join(dir, "endpoint.json")
	if _, err := ReadEndpoint(dir); !errors.Is(err, ErrNotRunning) || err.Error() != file+" does not exist; the application is not running" {
		t.Fatalf("ReadEndpoint without endpoint.json = %v", err)
	}
	pid := os.Getpid()
	// The transport of this system: unix on Unix, pipe on Windows.
	transport, connections := endpointTransport(t)
	writeEndpointFile(t, dir, `{"transport":"`+transport+`","address":"/tmp/app.sock","pid":`+strconv.Itoa(pid)+`}`)
	endpoint, err := ReadEndpoint(dir)
	if err != nil || endpoint.Address != "/tmp/app.sock" || endpoint.PID != pid {
		t.Fatalf("ReadEndpoint = %+v, %v", endpoint, err)
	}
	for _, c := range []struct{ text, want string }{
		{`{"transport":"` + transport + `","pid":12}`, file + " has no address or pid"},
		{`{"transport":"` + transport + `","address":"/tmp/app.sock","pid":0}`, file + " has no address or pid"},
		{`{"transport":"tcp","address":"127.0.0.1:1","pid":12}`, file + " has transport tcp; this command line connects to " + connections},
		{`{"transport":`, file + " is not valid JSON: unexpected end of JSON input"},
	} {
		writeEndpointFile(t, dir, c.text)
		if _, err := ReadEndpoint(dir); err == nil || err.Error() != c.want || errors.Is(err, ErrNotRunning) {
			t.Errorf("ReadEndpoint(%s) = %v, want %q", c.text, err, c.want)
		}
	}
}

// frameServer accepts one connection and answers its frames with answer, and closes it after the answer that returns true.
func frameServer(t *testing.T, answer func(request map[string]any, write func(string)) bool) string {
	t.Helper()
	// A socket address is limited to about a hundred bytes, so it lives in a short folder of the system.
	dir, err := os.MkdirTemp("", "sok-endpoint")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := os.RemoveAll(dir); err != nil {
			t.Error(err)
		}
	})
	system, err := supportplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	listener, address, err := system.ListenEndpoint(filepath.Join(dir, "e.sock"))
	if err != nil {
		t.Fatal(err)
	}
	served := make(chan error, 4)
	t.Cleanup(func() {
		if err := <-served; err != nil {
			t.Error(err)
		}
	})
	go func() {
		defer close(served)
		conn, err := listener.Accept()
		if closeErr := listener.Close(); err == nil {
			err = closeErr
		}
		if err != nil {
			served <- err
			return
		}
		defer func() {
			if err := conn.Close(); err != nil {
				served <- err
			}
		}()
		write := func(body string) {
			frame := binary.BigEndian.AppendUint32(nil, uint32(len(body)))
			if _, err := conn.Write(append(frame, body...)); err != nil {
				served <- err
			}
		}
		for {
			var header [4]byte
			if _, err := io.ReadFull(conn, header[:]); err != nil {
				return
			}
			body := make([]byte, binary.BigEndian.Uint32(header[:]))
			if _, err := io.ReadFull(conn, body); err != nil {
				served <- err
				return
			}
			var request map[string]any
			if err := json.Unmarshal(body, &request); err != nil {
				served <- err
				return
			}
			if answer(request, write) {
				return
			}
		}
	}()
	return address
}

// A request is written as one frame; the notifications before its answer go to Notify, the answer gives the result as the
// original JSON, and an error answer is returned with its code. Listen ends with the close of the connection.
// contract: cli.endpoint.request-receives-its-answer-after-the-notifications
func TestARequestReceivesItsAnswerAndTheNotificationsBeforeIt(t *testing.T) {
	address := frameServer(t, func(request map[string]any, write func(string)) bool {
		switch request["method"] {
		case "probe.echo":
			if params, _ := json.Marshal(request["params"]); string(params) != `{"a":1}` || request["jsonrpc"] != "2.0" || request["id"] != 1.0 {
				write(`{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"unexpected request"}}`)
				return false
			}
			write(`{"jsonrpc":"2.0","method":"probe.note","params":{"n":1}}`)
			write(`{"jsonrpc":"2.0","id":1,"result":{"ok": true}}`)
		case "probe.missing":
			write(`{"jsonrpc":"2.0","id":2,"error":{"code":-32601,"message":"no such method"}}`)
		case "probe.end":
			write(`{"jsonrpc":"2.0","id":3}`)
			write(`{"jsonrpc":"2.0","method":"probe.note","params":{"n":2}}`)
			return true
		}
		return false
	})
	transport, _ := endpointTransport(t)
	client, err := Dial(Endpoint{Transport: transport, Address: address, PID: os.Getpid()})
	if err != nil {
		t.Fatal(err)
	}
	var notes []string
	client.Notify = func(method string, params json.RawMessage) error {
		notes = append(notes, method+" "+string(params))
		return nil
	}
	result, err := client.Request("probe.echo", map[string]any{"a": 1})
	if err != nil || string(result) != `{"ok": true}` {
		t.Fatalf("Request(probe.echo) = %s, %v", result, err)
	}
	_, err = client.Request("probe.missing", nil)
	var endpointErr *EndpointError
	if !errors.As(err, &endpointErr) || endpointErr.Code != -32601 || err.Error() != "no such method (-32601)" {
		t.Fatalf("Request(probe.missing) = %v", err)
	}
	if result, err := client.Request("probe.end", nil); err != nil || string(result) != "null" {
		t.Fatalf("Request(probe.end) = %s, %v", result, err)
	}
	if err := client.Listen(); err == nil || err.Error() != "endpoint connection closed" {
		t.Fatalf("Listen = %v", err)
	}
	if want := []string{`probe.note {"n":1}`, `probe.note {"n":2}`}; len(notes) != 2 || notes[0] != want[0] || notes[1] != want[1] {
		t.Fatalf("notifications = %q, want %q", notes, want)
	}
	if err := client.Close(); err != nil {
		t.Fatal(err)
	}
}

// A frame whose length is over the limit is refused before its body is read, and a connection that closes inside the header
// is reported as closed.
// contract: cli.endpoint.frame-over-the-limit-is-refused
func TestAFrameOverTheLengthLimitIsRefused(t *testing.T) {
	read := func(header []byte) error {
		near, far := net.Pipe()
		written := make(chan error, 1)
		go func() {
			_, err := far.Write(header)
			if closeErr := far.Close(); err == nil {
				err = closeErr
			}
			written <- err
		}()
		client := &Client{conn: near, nextID: 1}
		_, err := client.read()
		if closeErr := client.Close(); closeErr != nil {
			t.Fatal(closeErr)
		}
		if writeErr := <-written; writeErr != nil {
			t.Fatal(writeErr)
		}
		return err
	}
	if err := read(binary.BigEndian.AppendUint32(nil, MaxFrameLength+1)); err == nil ||
		err.Error() != "invalid frame from endpoint: frame length "+strconv.Itoa(MaxFrameLength+1)+" exceeds limit "+strconv.Itoa(MaxFrameLength) {
		t.Fatalf("read of a long frame = %v", err)
	}
	if err := read([]byte{0, 0}); err == nil || err.Error() != "endpoint connection closed" {
		t.Fatalf("read of a cut header = %v", err)
	}
}
