package host

import (
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"strings"
	"sync"
	"unicode/utf8"

	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// deepLinkScheme is the URL scheme of deep links (docs/spec/native-host.md#deep-links).
const deepLinkScheme = "soksak"

// deepLinkMaxLength is the maximum number of characters of a deep link URL.
const deepLinkMaxLength = 8192

// errInvalidPercent is the refusal of a query that holds an invalid percent-encoding.
var errInvalidPercent = errors.New("invalid percent-encoding")

// DeepLink is a parsed deep link: the declared command <owner>.<command> and its string parameters.
type DeepLink struct {
	Owner   string
	Command string
	Params  map[string]string
}

// Name is the declared command name of the link.
func (l DeepLink) Name() string { return l.Owner + "." + l.Command }

// ParseDeepLink parses the URL value of a deep link. An error text is the reason of the refusal.
func ParseDeepLink(value string) (DeepLink, error) {
	if utf8.RuneCountInString(value) > deepLinkMaxLength {
		return DeepLink{}, fmt.Errorf("URL is longer than %d characters", deepLinkMaxLength)
	}
	parsed, err := url.Parse(value)
	if err != nil {
		return DeepLink{}, errors.New("URL does not parse")
	}
	if parsed.Scheme != deepLinkScheme {
		return DeepLink{}, fmt.Errorf("scheme %q is not soksak", parsed.Scheme)
	}
	if parsed.Host == "" {
		return DeepLink{}, errors.New("owner is missing")
	}
	command := strings.TrimPrefix(parsed.EscapedPath(), "/")
	if command == "" {
		return DeepLink{}, errors.New("command is missing")
	}
	if strings.Contains(command, "/") {
		return DeepLink{}, errors.New("command has more than one segment")
	}
	params, err := deepLinkParams(parsed.RawQuery)
	if err != nil {
		return DeepLink{}, err
	}
	return DeepLink{Owner: parsed.Host, Command: command, Params: params}, nil
}

// deepLinkParams splits the raw query into its parameters. An empty segment is skipped. A name that is empty or repeats is refused.
func deepLinkParams(raw string) (map[string]string, error) {
	params := map[string]string{}
	for _, segment := range strings.Split(raw, "&") {
		if segment == "" {
			continue
		}
		// default: a segment without `=` is a name with an empty value, as in the query of a form.
		rawName, rawValue, _ := strings.Cut(segment, "=")
		name, err := decodeComponent(rawName)
		if err != nil {
			return nil, err
		}
		if name == "" {
			return nil, errors.New("parameter name is empty")
		}
		if _, repeated := params[name]; repeated {
			return nil, fmt.Errorf("parameter %s is repeated", name)
		}
		value, err := decodeComponent(rawValue)
		if err != nil {
			return nil, err
		}
		params[name] = value
	}
	return params, nil
}

// decodeComponent decodes a query name or value: `+` is a space and each percent sign is followed by two hexadecimal digits.
// The decoded text must be valid UTF-8.
func decodeComponent(raw string) (string, error) {
	decoded := make([]byte, 0, len(raw))
	for i := 0; i < len(raw); i++ {
		switch raw[i] {
		case '+':
			decoded = append(decoded, ' ')
		case '%':
			if i+2 >= len(raw) || !isHexDigit(raw[i+1]) || !isHexDigit(raw[i+2]) {
				return "", errInvalidPercent
			}
			decoded = append(decoded, unhex(raw[i+1])<<4|unhex(raw[i+2]))
			i += 2
		default:
			decoded = append(decoded, raw[i])
		}
	}
	if !utf8.Valid(decoded) {
		return "", errInvalidPercent
	}
	return string(decoded), nil
}

func isHexDigit(c byte) bool {
	return ('0' <= c && c <= '9') || ('a' <= c && c <= 'f') || ('A' <= c && c <= 'F')
}

func unhex(c byte) byte {
	switch {
	case '0' <= c && c <= '9':
		return c - '0'
	case 'a' <= c && c <= 'f':
		return c - 'a' + 10
	default:
		return c - 'A' + 10
	}
}

// DeepLinkQueue is the one ordered handoff of the deep links of a host. It holds the links that arrive before the first window is
// ready, and one goroutine of the queue runs the links one at a time in arrival order once it is ready. The zero value holds no
// link and is not ready.
type DeepLinkQueue struct {
	mu       sync.Mutex
	pending  []string
	draining bool
	ready    bool
}

// Keep adds the value to the queue in arrival order and returns without waiting for a link to run. Once the queue is ready, the
// goroutine of the queue runs it after the links that arrived before it; run runs the links when this call starts that goroutine.
func (q *DeepLinkQueue) Keep(value string, run func(string)) {
	q.mu.Lock()
	q.pending = append(q.pending, value)
	if q.ready {
		q.startDrain(run)
	}
	q.mu.Unlock()
}

// Ready marks the queue ready and starts the run of the held links in arrival order with run. It returns without waiting for a link
// to run. A call after the first one does nothing.
func (q *DeepLinkQueue) Ready(run func(string)) {
	q.mu.Lock()
	if !q.ready {
		q.ready = true
		q.startDrain(run)
	}
	q.mu.Unlock()
}

// startDrain starts the goroutine of the queue when the queue holds a link and runs no goroutine. Call it with mu held.
func (q *DeepLinkQueue) startDrain(run func(string)) {
	if q.draining || len(q.pending) == 0 {
		return
	}
	q.draining = true
	routine.Go("deep-link", func() { q.drain(run) })
}

// drain runs the held links one at a time in arrival order and ends when the queue holds no link.
func (q *DeepLinkQueue) drain(run func(string)) {
	q.mu.Lock()
	for len(q.pending) > 0 {
		value := q.pending[0]
		q.pending = q.pending[1:]
		q.mu.Unlock()
		run(value)
		q.mu.Lock()
	}
	q.draining = false
	q.mu.Unlock()
}

// openDeepLink hands the deep link value to the queue of the host, which runs it once the first window is ready
// (docs/spec/native-host.md#deep-links). It returns without waiting for the link to run, so a delivering thread calls it for each
// link in arrival order. It is not exported: an exported method of Host is a call of the entrance, and this value is not a call
// argument.
func (h *Host) openDeepLink(value string) {
	h.deepLinks.Keep(value, h.runDeepLink)
}

// runDeepLink runs the deep link value as the declared command of the key window, or of the first window when none is key.
// A refusal is written once as the error host deep link (docs/spec/native-host.md#deep-links).
func (h *Host) runDeepLink(value string) {
	link, err := ParseDeepLink(value)
	if err != nil {
		LogError("deep link", fmt.Sprintf("%s: %s", value, err))
		return
	}
	windows := hostBackend{h}.Windows()
	if len(windows) == 0 {
		LogError("deep link", fmt.Sprintf("%s: no window is open", value))
		return
	}
	window := windows[0].Window
	for _, entry := range windows {
		if entry.Key {
			window = entry.Window
			break
		}
	}
	params, err := json.Marshal(map[string]any{"window": window, "name": link.Name(), "params": link.Params})
	if err != nil {
		LogError("deep link", fmt.Sprintf("%s: %s", value, err))
		return
	}
	if _, err := commandRun(h.endpoint, nil, params, nil); err != nil {
		LogError("deep link", fmt.Sprintf("%s: %s", value, err))
	}
}
