package platform

import (
	"net"
	"strings"

	sokwindows "github.com/soksak-app/core/packages/sok/go/src/platform/windows"
)

// EndpointAddress is the address that a check listens on at path and writes in `endpoint.json` or in a fixture line: a pipe name
// is no path of the file system, so the name is the path under `\\.\pipe\` with each backslash written as a slash, the one
// character that a pipe name cannot hold. The Rust host tests name the pipe of a path the same way.
func EndpointAddress(path string) string {
	return `\\.\pipe\` + strings.ReplaceAll(path, `\`, "/")
}

// ListenLocal listens on the named pipe at the address of path, the transport of the endpoint and of the persistent services on
// Windows (docs/spec/endpoint.md#transport), which only the current user opens.
func ListenLocal(path string) (net.Listener, error) {
	return sokwindows.ListenPipe(EndpointAddress(path))
}
