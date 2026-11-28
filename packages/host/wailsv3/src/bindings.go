package adapter

// The bound type of the Wails binding service (docs/spec/hosts.md#mygo-host): the name of the service is the package path of this
// file and the name of the type, so the generated page bindings keep calling it.

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"strings"
	"sync"

	"github.com/wailsapp/wails/v3/pkg/application"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// bindingService is the name of the Wails binding service of Bindings.
const bindingService = "github.com/soksak-app/core/packages/host/wailsv3/src.Bindings"

// Bindings passes each call of a page to the bindings of the language host library.
type Bindings struct {
	bindings *host.Bindings
}

// NewBindings returns the bound type of the host calls of target.
func NewBindings(target any) (*Bindings, error) {
	bindings, err := host.NewBindings(target, bindingService)
	if err != nil {
		return nil, fmt.Errorf("host calls: %w", err)
	}
	return &Bindings{bindings: bindings}, nil
}

// callRecord holds the writer of the calls of the pages, nil when no writer was set.
var callRecord struct {
	mu sync.Mutex
	w  io.Writer
}

// RecordCallsTo writes each call of a page to w as a line `call <json>` in the order of the calls. The object holds `name`, `payload`
// (the arguments), `cids` and the reply of the host, `result` or `error`. The windowed producer child of the page-wire cases sets it
// before it runs the application; the application does not set it.
func RecordCallsTo(w io.Writer) {
	callRecord.mu.Lock()
	defer callRecord.mu.Unlock()
	callRecord.w = w
}

// Call runs the method `method` of the host for the window of the call, with the correlation identifiers cids of the operation that
// the call carries out.
func (b *Bindings) Call(ctx context.Context, method string, args []json.RawMessage, cids []string) (any, error) {
	if window, ok := ctx.Value(application.WindowKey).(*application.WebviewWindow); ok {
		ctx = host.WithFrontend(ctx, Frontend{window: window})
	}
	result, err := b.bindings.Call(ctx, method, args, cids)
	recordCall(method, args, cids, result, err)
	return result, err
}

// pageMethodName returns the name that the page uses for the method, which is the name of the binding with its first letter in lower
// case (the runtime maps the page name windowReady to the binding WindowReady). The page-wire cases name calls by the page names.
func pageMethodName(method string) string {
	if method == "" {
		return method
	}
	return strings.ToLower(method[:1]) + method[1:]
}

// recordCall writes the call and its reply as one line when a writer is set. A call that cannot be written to the writer is reported
// on the standard error, because the reply of the call does not depend on the line.
func recordCall(method string, args []json.RawMessage, cids []string, result any, callErr error) {
	callRecord.mu.Lock()
	defer callRecord.mu.Unlock()
	if callRecord.w == nil {
		return
	}
	if cids == nil {
		cids = []string{}
	}
	// The payload of a call is its one argument, as a case records it. A call without an argument has none, and a call with several
	// arguments keeps the list, which the case cannot record as its payload.
	var payload any
	switch len(args) {
	case 0:
	case 1:
		payload = args[0]
	default:
		payload = args
	}
	record := map[string]any{"name": pageMethodName(method), "payload": payload, "cids": cids}
	if callErr != nil {
		record["error"] = callErr.Error()
	} else {
		record["result"] = result
	}
	line, err := json.Marshal(record)
	if err != nil {
		fmt.Fprintf(os.Stderr, "page call %s: the reply is not JSON: %v\n", method, err)
		return
	}
	if _, err := fmt.Fprintf(callRecord.w, "call %s\n", line); err != nil {
		fmt.Fprintf(os.Stderr, "page call %s: the line was not written: %v\n", method, err)
	}
}
