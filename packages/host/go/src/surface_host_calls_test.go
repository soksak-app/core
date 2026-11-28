package host

import (
	"reflect"
	"strings"
	"testing"
)

// The names that the view page answers itself, so the host serves no binding for them (docs/spec/native-surfaces.md#view-surfaces).
var viewAnsweredHostCalls = map[string]bool{"registered": true, "changed": true}

// Each name of surfaceHostCalls is served by a binding of the Host, which the Go runtime exposes to the page, so the constant does
// not drift from the bindings (docs/spec/host-contract.md#contract-cases, host-calls.surface.names-have-bindings). A name without a
// binding fails here.
// contract: host-calls.surface.names-have-bindings
func TestEachSurfaceHostCallIsServedByAHostBinding(t *testing.T) {
	host := reflect.TypeOf(&Host{})
	for name := range surfaceHostCalls {
		if viewAnsweredHostCalls[name] {
			continue
		}
		method := strings.ToUpper(name[:1]) + name[1:]
		if _, ok := host.MethodByName(method); !ok {
			t.Errorf("surfaceHostCalls names %s, which has no Host binding %s", name, method)
		}
	}
	for name := range viewAnsweredHostCalls {
		if !surfaceHostCalls[name] {
			t.Errorf("the view-answered name %s is missing from surfaceHostCalls", name)
		}
	}
}
