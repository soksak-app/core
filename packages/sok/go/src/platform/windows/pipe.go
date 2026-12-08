//go:build windows

package windows

// The named pipe of the local endpoint (docs/spec/endpoint.md#transport): the listener that a host creates and the connection
// that the sok and a host open as clients. The standard library has no named pipe, so both are the ones of go-winio, which
// creates the first instance of the name with FILE_CREATE, the disposition that fails when the name exists, and every instance
// with PIPE_REJECT_REMOTE_CLIENTS.

import (
	"context"
	"fmt"
	"net"

	"github.com/Microsoft/go-winio"
	sys "golang.org/x/sys/windows"
)

// pipeBuffer is the size in bytes of the input and the output buffer of each pipe instance.
const pipeBuffer = 64 * 1024

// currentUserOnly is the security descriptor of the pipe in SDDL: a protected DACL whose one entry grants GENERIC_ALL to the user
// of the token of this process, so no inherited or default entry grants another user.
func currentUserOnly() (string, error) {
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return "", fmt.Errorf("cannot read the user of the process: %w", err)
	}
	return fmt.Sprintf("D:P(A;;GA;;;%s)", user.User.Sid.String()), nil
}

// ListenPipe creates the named pipe name that only the current user can open.
func ListenPipe(name string) (net.Listener, error) {
	descriptor, err := currentUserOnly()
	if err != nil {
		return nil, err
	}
	return winio.ListenPipe(name, &winio.PipeConfig{
		SecurityDescriptor: descriptor,
		// A buffer of 0 bytes, the default of go-winio, ends each write only when the client reads it, so the bytes that an end
		// writes before it closes a connection would be discarded with the handle.
		InputBufferSize:  pipeBuffer,
		OutputBufferSize: pipeBuffer,
	})
}

// DialPipe opens the named pipe at address as a client. The open waits while every instance of the pipe serves another client
// (ERROR_PIPE_BUSY) and fails at once when the pipe does not exist.
func DialPipe(address string) (net.Conn, error) {
	return winio.DialPipeContext(context.Background(), address)
}
