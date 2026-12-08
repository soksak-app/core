package support

// The endpoint of a test: the listener of the operating system that runs the tests and the address that endpoint.json names.

import (
	"net"

	"github.com/soksak-app/core/packages/sok/go/tests/support/platform"
)

// ListenEndpoint listens on the endpoint of a test whose socket would lie at path, and returns the listener and the address that
// endpoint.json names: the socket path on Unix, a named pipe on Windows.
func ListenEndpoint(path string) (net.Listener, string, error) {
	system, err := platform.Current()
	if err != nil {
		return nil, "", err
	}
	return system.ListenEndpoint(path)
}
