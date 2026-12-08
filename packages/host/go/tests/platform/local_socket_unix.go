//go:build !windows

package platform

import "net"

// EndpointAddress is the address that a check listens on at path and writes in `endpoint.json` or in a fixture line: the path of
// the Unix socket itself.
func EndpointAddress(path string) string {
	return path
}

// ListenLocal listens on the Unix socket at path, the transport of the endpoint and of the persistent services on macOS and
// Linux (docs/spec/endpoint.md#transport).
func ListenLocal(path string) (net.Listener, error) {
	return net.Listen("unix", path)
}
