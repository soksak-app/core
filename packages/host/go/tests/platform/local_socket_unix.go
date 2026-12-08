//go:build !windows

package platform

import (
	"errors"
	"net"
	"os"
)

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

// EndpointTransport is the transport of the endpoint in `endpoint.json` (docs/spec/endpoint.md#transport).
const EndpointTransport = "unix"

// DialLocal connects to the Unix socket at address.
func DialLocal(address string) (net.Conn, error) {
	return net.Dial("unix", address)
}

// EndpointAddressExists answers whether the socket of an endpoint exists at address.
func EndpointAddressExists(address string) (bool, error) {
	_, err := os.Lstat(address)
	if errors.Is(err, os.ErrNotExist) {
		return false, nil
	}
	return err == nil, err
}
