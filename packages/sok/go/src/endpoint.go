package sok

// Connects to the local endpoint of a running application (docs/spec/endpoint.md) and sends JSON-RPC requests. A frame
// is a 4-byte big-endian length followed by a UTF-8 JSON body.

import (
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"os"
	"path/filepath"
	"sync"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// MaxFrameLength is the maximum length of a frame body.
const MaxFrameLength = 16 * 1024 * 1024

// Endpoint is the endpoint.json of the configuration directory.
type Endpoint struct {
	Transport string `json:"transport"`
	Address   string `json:"address"`
	PID       int    `json:"pid"`
}

// EndpointError is a JSON-RPC error that the endpoint returned.
type EndpointError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

func (e *EndpointError) Error() string { return fmt.Sprintf("%s (%d)", e.Message, e.Code) }

// RefusalReason is the reason of an error that refuses the request itself, or "": the answer that a requester receives for its own
// fault or for a request that came early, which is no failure of the application (docs/spec/logging.md#entrances): params that the
// method refuses (-32602), a name that nothing declares (1001), a declared name that no owner has registered yet (1002), and a
// process of no surface (1014).
func RefusalReason(err error) string {
	var refused *EndpointError
	if !errors.As(err, &refused) {
		return ""
	}
	switch refused.Code {
	case -32602:
		return "invalid-params"
	case 1001:
		return "unknown-name"
	case 1002:
		return "not-registered"
	case 1014:
		return "process-of-no-surface"
	}
	return ""
}

// UnmarshalJSON reads an error member, which names its code and its message. A member without either is refused, so no empty
// message or code stands for it.
func (e *EndpointError) UnmarshalJSON(data []byte) error {
	var raw struct {
		Code    *int    `json:"code"`
		Message *string `json:"message"`
	}
	if err := json.Unmarshal(data, &raw); err != nil {
		return err
	}
	if raw.Code == nil {
		return errors.New("invalid frame from endpoint: error has no code")
	}
	if raw.Message == nil {
		return errors.New("invalid frame from endpoint: error has no message")
	}
	e.Code, e.Message = *raw.Code, *raw.Message
	return nil
}

// ErrNotRunning is the error of ReadEndpoint when the configuration directory names no running application: endpoint.json does
// not exist, or its process is not running.
var ErrNotRunning = errors.New("the application is not running")

// notRunning is an error of ReadEndpoint whose text names the file, and which is ErrNotRunning.
type notRunning struct{ text string }

func (e notRunning) Error() string        { return e.text }
func (e notRunning) Is(target error) bool { return target == ErrNotRunning }

// ReadEndpoint reads endpoint.json of configDir and checks that its transport belongs to this platform and that its
// process is running. The host replaces the file when it publishes the endpoint, so the read shares its deletion
// (docs/spec/cli.md#operating-systems).
func ReadEndpoint(configDir string) (Endpoint, error) {
	file := filepath.Join(configDir, "endpoint.json")
	data, err := platform.ReadSharedFile(file)
	if errors.Is(err, os.ErrNotExist) {
		return Endpoint{}, notRunning{fmt.Sprintf("%s does not exist; the application is not running", file)}
	}
	if err != nil {
		return Endpoint{}, fileError(file, err)
	}
	var endpoint Endpoint
	if err := json.Unmarshal(data, &endpoint); err != nil {
		return Endpoint{}, fmt.Errorf("%s is not valid JSON: %w", file, err)
	}
	if endpoint.Address == "" || endpoint.PID <= 0 {
		return Endpoint{}, fmt.Errorf("%s has no address or pid", file)
	}
	current, err := platform.Current()
	if err != nil {
		return Endpoint{}, err
	}
	if transport, connections := current.EndpointTransport(); endpoint.Transport != transport {
		return Endpoint{}, fmt.Errorf("%s has transport %s; this command line connects to %s", file, endpoint.Transport, connections)
	}
	if err := current.ProcessRunning(endpoint.PID); err != nil {
		return Endpoint{}, notRunning{fmt.Sprintf("%s names process %d, which is not running", file, endpoint.PID)}
	}
	return endpoint, nil
}

// Client is one endpoint connection. It sends requests one after another and waits for each response; notifications
// that arrive in between go to Notify.
type Client struct {
	conn      net.Conn
	nextID    int
	closeOnce sync.Once
	closeErr  error
	// Notify receives the notifications that arrive while a response is awaited.
	Notify func(method string, params json.RawMessage) error
}

// Dial connects to the socket or the named pipe of the endpoint.
func Dial(endpoint Endpoint) (*Client, error) {
	current, err := platform.Current()
	if err != nil {
		return nil, err
	}
	conn, err := current.DialEndpoint(endpoint.Address)
	if err != nil {
		return nil, fmt.Errorf("cannot connect to %s: %w", endpoint.Address, err)
	}
	return &Client{conn: conn, nextID: 1}, nil
}

// Close closes the connection.
// Close closes the connection and returns its result. From the second call on, it returns the result of the first
// close.
func (c *Client) Close() error {
	c.closeOnce.Do(func() {
		if err := c.conn.Close(); err != nil {
			c.closeErr = fmt.Errorf("endpoint connection: %s", osReason(err))
		}
	})
	return c.closeErr
}

func (c *Client) write(message any) error {
	body, err := json.Marshal(message)
	if err != nil {
		return err
	}
	return c.writeFrame(body)
}

// writeFrame writes body, one JSON message, as one frame.
func (c *Client) writeFrame(body []byte) error {
	if len(body) > MaxFrameLength {
		return fmt.Errorf("frame length %d exceeds limit %d", len(body), MaxFrameLength)
	}
	frame := make([]byte, 4+len(body))
	binary.BigEndian.PutUint32(frame, uint32(len(body)))
	copy(frame[4:], body)
	_, err := c.conn.Write(frame)
	return err
}

type message struct {
	ID     *int            `json:"id"`
	Method string          `json:"method"`
	Params json.RawMessage `json:"params"`
	Result json.RawMessage `json:"result"`
	Error  *EndpointError  `json:"error"`
}

// Read reads the next message. When the connection is closed, it returns the error "endpoint connection closed".
func (c *Client) read() (message, error) {
	body, err := c.readFrame()
	if err != nil {
		return message{}, err
	}
	var m message
	if err := json.Unmarshal(body, &m); err != nil {
		return message{}, fmt.Errorf("invalid frame from endpoint: %w", err)
	}
	return m, nil
}

// readFrame reads the body of the next frame. When the connection is closed, it returns the error "endpoint connection closed".
func (c *Client) readFrame() ([]byte, error) {
	var header [4]byte
	if _, err := io.ReadFull(c.conn, header[:]); err != nil {
		if errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
			return nil, errors.New("endpoint connection closed")
		}
		return nil, fmt.Errorf("endpoint connection failed: %w", err)
	}
	length := binary.BigEndian.Uint32(header[:])
	if length > MaxFrameLength {
		return nil, fmt.Errorf("invalid frame from endpoint: frame length %d exceeds limit %d", length, MaxFrameLength)
	}
	body := make([]byte, length)
	if _, err := io.ReadFull(c.conn, body); err != nil {
		return nil, errors.New("endpoint connection closed")
	}
	return body, nil
}

// Request sends the method and returns its result as the original JSON. Without a result, it returns null.
func (c *Client) Request(method string, params any) (json.RawMessage, error) {
	id := c.nextID
	c.nextID++
	request := map[string]any{"jsonrpc": "2.0", "id": id, "method": method}
	if params != nil {
		request["params"] = params
	}
	if err := c.write(request); err != nil {
		return nil, err
	}
	for {
		m, err := c.read()
		if err != nil {
			return nil, err
		}
		if m.ID == nil {
			if c.Notify != nil {
				if err := c.Notify(m.Method, m.Params); err != nil {
					return nil, err
				}
			}
			continue
		}
		if *m.ID != id {
			return nil, fmt.Errorf("endpoint answered request %d while %d was pending", *m.ID, id)
		}
		if m.Error != nil {
			return nil, m.Error
		}
		if len(m.Result) == 0 {
			return json.RawMessage("null"), nil
		}
		return m.Result, nil
	}
}

// Listen passes notifications to Notify until the connection closes. The return value is the reason the connection
// ended.
func (c *Client) Listen() error {
	for {
		m, err := c.read()
		if err != nil {
			return err
		}
		if m.ID != nil {
			return fmt.Errorf("endpoint sent an answer to request %d that is not pending", *m.ID)
		}
		if c.Notify != nil {
			if err := c.Notify(m.Method, m.Params); err != nil {
				return err
			}
		}
	}
}
