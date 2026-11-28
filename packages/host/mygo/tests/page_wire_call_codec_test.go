package adapter_test

// The codec of the call lines of the windowed page-wire producer: the object of a call with its reply, written as `call <json>` and read back
// with the refusals of docs/spec/cases/page-wire/README.md#steps.

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"strings"
)

// pageWireReply is the reply of the host to a call: exactly one of result and error is present.
type pageWireReply struct {
	Result json.RawMessage `json:"result,omitempty"`
	Error  *string         `json:"error,omitempty"`
}

// pageWireCallLine is one call of the page with the reply of the host.
type pageWireCallLine struct {
	Name    string          `json:"name"`
	Payload json.RawMessage `json:"payload,omitempty"`
	Cids    []string        `json:"cids,omitempty"`
	Reply   pageWireReply   `json:"reply"`
}

// encodePageWireCallLine writes one call as its line, `call <json>`.
func encodePageWireCallLine(call pageWireCallLine) (string, error) {
	body, err := json.Marshal(call)
	if err != nil {
		return "", fmt.Errorf("the call %q cannot be encoded: %w", call.Name, err)
	}
	return "call " + string(body), nil
}

// decodePageWireCallLine reads one call line. It refuses a line without the `call ` prefix, an object with a member that the call does
// not have, a call without a name, trailing data after the object, and a reply that holds neither or both of result and error.
func decodePageWireCallLine(line string) (pageWireCallLine, error) {
	body, isCall := strings.CutPrefix(line, "call ")
	if !isCall {
		return pageWireCallLine{}, fmt.Errorf("the line %q is not a call line", line)
	}
	decoder := json.NewDecoder(strings.NewReader(body))
	decoder.DisallowUnknownFields()
	var call pageWireCallLine
	if err := decoder.Decode(&call); err != nil {
		return pageWireCallLine{}, fmt.Errorf("the call line %q holds no call object: %w", line, err)
	}
	if _, err := decoder.Token(); !errors.Is(err, io.EOF) {
		return pageWireCallLine{}, fmt.Errorf("the call line %q has data after its call object", line)
	}
	if call.Name == "" {
		return pageWireCallLine{}, fmt.Errorf("the call line %q names no call", line)
	}
	hasResult := len(call.Reply.Result) > 0
	hasError := call.Reply.Error != nil
	if hasResult == hasError {
		return pageWireCallLine{}, fmt.Errorf("the reply of %q holds result %t and error %t, want exactly one", call.Name, hasResult, hasError)
	}
	return call, nil
}
