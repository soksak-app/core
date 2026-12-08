package platform

import (
	"errors"
	"fmt"
	"net"
	"strings"
	"unsafe"

	"golang.org/x/sys/windows"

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

// EndpointTransport is the transport of the endpoint in `endpoint.json` (docs/spec/endpoint.md#transport).
const EndpointTransport = "pipe"

// DialLocal connects to the named pipe at address, the name of its pipe.
func DialLocal(address string) (net.Conn, error) {
	return sokwindows.DialPipe(address)
}

// EndpointAddressExists answers whether the pipe of an endpoint exists at address. WaitNamedPipe answers at once for a pipe
// with a free instance, waits for a pipe whose instances all serve clients and fails with ERROR_FILE_NOT_FOUND for a name that
// no pipe holds; it connects no client, so the endpoint serves no connection of the check.
func EndpointAddressExists(address string) (bool, error) {
	name, err := windows.UTF16PtrFromString(address)
	if err != nil {
		return false, err
	}
	err = waitNamedPipe(name, 1)
	switch {
	case err == nil, errors.Is(err, windows.ERROR_SEM_TIMEOUT):
		return true, nil
	case errors.Is(err, windows.ERROR_FILE_NOT_FOUND):
		return false, nil
	}
	return false, fmt.Errorf("wait for the pipe %s: %w", address, err)
}

// procWaitNamedPipe is WaitNamedPipeW of kernel32, which x/sys/windows does not declare.
var procWaitNamedPipe = windows.NewLazySystemDLL("kernel32.dll").NewProc("WaitNamedPipeW")

func waitNamedPipe(name *uint16, timeout uint32) error {
	if result, _, err := procWaitNamedPipe.Call(uintptr(unsafe.Pointer(name)), uintptr(timeout)); result == 0 {
		return err
	}
	return nil
}
