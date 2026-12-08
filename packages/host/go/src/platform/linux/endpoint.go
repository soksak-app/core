//go:build linux

package linux

// The Unix domain socket of the local endpoint, the transfer images that a persistent connection carries, and the process
// entries of the process table of Linux (`/proc`).

import (
	"errors"
	"fmt"
	"io"
	"math"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	"golang.org/x/sys/unix"
)

// privateDirectory makes path a directory that only the current user can access. When it already exists, it checks the kind,
// the owner and the permissions in turn. It fails when another user can access the socket.
func privateDirectory(path string) error {
	if err := os.MkdirAll(filepath.Dir(path), 0700); err != nil {
		return err
	}
	if err := os.Mkdir(path, 0700); err != nil && !os.IsExist(err) {
		return err
	}
	info, err := os.Lstat(path)
	if err != nil {
		return err
	}
	if !info.IsDir() {
		return fmt.Errorf("%s is not a directory", path)
	}
	stat, ok := info.Sys().(*syscall.Stat_t)
	if !ok || int(stat.Uid) != os.Geteuid() {
		return fmt.Errorf("%s belongs to another user", path)
	}
	if info.Mode().Perm() != 0700 {
		return fmt.Errorf("%s has mode %o, want 700", path, info.Mode().Perm())
	}
	return nil
}

// removeEnded removes from directory the application sockets that ended processes left. A process that was killed cannot
// delete its own socket. When a process with the number exists, the socket is kept even if the process is another program.
func removeEnded(directory, application string) error {
	entries, err := os.ReadDir(directory)
	if err != nil {
		return err
	}
	for _, entry := range entries {
		number, found := strings.CutPrefix(entry.Name(), application+"-")
		number, suffixed := strings.CutSuffix(number, ".sock")
		pid, err := strconv.Atoi(number)
		if !found || !suffixed || err != nil || pid <= 0 {
			continue
		}
		if syscall.Kill(pid, 0) != syscall.ESRCH {
			continue
		}
		if err := os.Remove(filepath.Join(directory, entry.Name())); err != nil && !os.IsNotExist(err) {
			return err
		}
	}
	return nil
}

// socketPathLimit is the length in bytes of a unix socket path. sockaddr_un.sun_path has 108 bytes on Linux (sys/un.h), and the
// last of them is the terminating NUL.
const socketPathLimit = 107

// Listen creates a Unix domain socket in directory, a 0700 directory that only this user accesses. It first removes the sockets
// that ended processes left. A path over the limit of a socket path is refused before the directory is changed.
func (implementation) Listen(directory, application string) (net.Listener, platform.Endpoint, error) {
	address := filepath.Join(directory, fmt.Sprintf("%s-%d.sock", application, os.Getpid()))
	if len(address) > socketPathLimit {
		return nil, platform.Endpoint{}, fmt.Errorf("endpoint socket path %s is %d bytes, over the limit of %d bytes of a unix socket address", address, len(address), socketPathLimit)
	}
	if err := privateDirectory(directory); err != nil {
		return nil, platform.Endpoint{}, err
	}
	if err := removeEnded(directory, application); err != nil {
		return nil, platform.Endpoint{}, err
	}
	// A socket that a previous process with the same process number left.
	if err := os.Remove(address); err != nil && !os.IsNotExist(err) {
		return nil, platform.Endpoint{}, err
	}
	listener, err := net.Listen("unix", address)
	if err != nil {
		return nil, platform.Endpoint{}, err
	}
	if err := os.Chmod(address, 0600); err != nil {
		if closeErr := listener.Close(); closeErr != nil {
			return nil, platform.Endpoint{}, errors.Join(err, closeErr)
		}
		return nil, platform.Endpoint{}, err
	}
	return listener, platform.Endpoint{Transport: "unix", Address: address}, nil
}

// PeerProcess reads the process that connected conn with getsockopt SOL_SOCKET SO_PEERCRED, which the kernel records when the
// peer connects (docs/spec/sidecars.md#process-identity).
func (implementation) PeerProcess(conn net.Conn) (int, error) {
	unixConn, ok := conn.(*net.UnixConn)
	if !ok {
		return 0, fmt.Errorf("the endpoint connection is not a unix socket")
	}
	raw, err := unixConn.SyscallConn()
	if err != nil {
		return 0, err
	}
	var credentials *unix.Ucred
	var readErr error
	if err := raw.Control(func(fd uintptr) {
		credentials, readErr = unix.GetsockoptUcred(int(fd), unix.SOL_SOCKET, unix.SO_PEERCRED)
	}); err != nil {
		return 0, err
	}
	if readErr != nil {
		return 0, fmt.Errorf("cannot read the peer process of the connection: %w", systemError(readErr))
	}
	return int(credentials.Pid), nil
}

// ProcessEntry reads the parent and the start time of pid from /proc/<pid>/stat: field 4 is the parent and field 22 the start
// time in clock ticks after the boot, whose time is the btime line of /proc/stat (proc(5)). A process that is not in the table
// is not found.
func (implementation) ProcessEntry(pid int) (platform.ProcessEntry, bool, error) {
	if pid <= 0 || pid > math.MaxInt32 {
		return platform.ProcessEntry{}, false, nil
	}
	path := fmt.Sprintf("/proc/%d/stat", pid)
	stat, err := os.ReadFile(path)
	if errors.Is(err, os.ErrNotExist) {
		return platform.ProcessEntry{}, false, nil
	}
	if err != nil {
		return platform.ProcessEntry{}, false, fmt.Errorf("cannot read process %d: %w", pid, err)
	}
	// The command field is in parentheses and may hold spaces and parentheses, so the fields after it start after the last ')'.
	end := strings.LastIndexByte(string(stat), ')')
	if end < 0 {
		return platform.ProcessEntry{}, false, fmt.Errorf("cannot read process %d: %s has no command field", pid, path)
	}
	fields := strings.Fields(string(stat[end+1:]))
	field := func(number int) (int64, error) {
		if number-3 >= len(fields) {
			return 0, fmt.Errorf("cannot read process %d: %s has no field %d", pid, path, number)
		}
		value, err := strconv.ParseInt(fields[number-3], 10, 64)
		if err != nil {
			return 0, fmt.Errorf("cannot read process %d: field %d of %s: %w", pid, number, path, err)
		}
		return value, nil
	}
	parent, err := field(4)
	if err != nil {
		return platform.ProcessEntry{}, false, err
	}
	ticks, err := field(22)
	if err != nil {
		return platform.ProcessEntry{}, false, err
	}
	boot, err := bootTime()
	if err != nil {
		return platform.ProcessEntry{}, false, err
	}
	return platform.ProcessEntry{Parent: int(parent), Started: boot*1000 + ticks*1000/clockTicks}, true, nil
}

// clockTicks is the number of clock ticks per second of the start times in /proc, USER_HZ, which the kernel fixes at 100 for
// user space on every architecture that Linux supports (sysconf(_SC_CLK_TCK) answers it); Go has no sysconf without cgo.
const clockTicks = 100

// bootTime reads the boot time in seconds since the Unix epoch from the btime line of /proc/stat.
func bootTime() (int64, error) {
	stat, err := os.ReadFile("/proc/stat")
	if err != nil {
		return 0, fmt.Errorf("cannot read the boot time: %w", err)
	}
	for _, line := range strings.Split(string(stat), "\n") {
		if value, found := strings.CutPrefix(line, "btime "); found {
			boot, err := strconv.ParseInt(strings.TrimSpace(value), 10, 64)
			if err != nil {
				return 0, fmt.Errorf("cannot read the boot time: btime of /proc/stat: %w", err)
			}
			return boot, nil
		}
	}
	return 0, errors.New("cannot read the boot time: /proc/stat has no btime line")
}

// WaitServiceProcessEnd waits for the end of the service process pid on a pidfd of the process, which poll reports readable when
// the process ends, also while it stays a zombie, or for stop, which writes to an eventfd of the same poll. A process that does
// not exist has ended; pidfd_open answers ESRCH for it.
func (implementation) WaitServiceProcessEnd(pid int, stop <-chan struct{}) (ended bool, err error) {
	if pid <= 0 || pid > math.MaxInt32 {
		return true, nil
	}
	process, err := unix.PidfdOpen(pid, 0)
	if errors.Is(err, unix.ESRCH) {
		return true, nil
	}
	if err != nil {
		return false, fmt.Errorf("cannot wait for service process %d: pidfd: %w", pid, err)
	}
	defer closeWaitDescriptor(&err, pid, "pidfd", process)
	wake, err := unix.Eventfd(0, unix.EFD_CLOEXEC)
	if err != nil {
		return false, fmt.Errorf("cannot wait for service process %d: stop event: %w", pid, err)
	}
	defer closeWaitDescriptor(&err, pid, "stop event", wake)
	// The write runs before the eventfd closes: the wait ends the stop goroutine and waits for it. A write that fails leaves the
	// wait to the end of the process, and the wait returns that failure with its answer.
	done, triggered := make(chan struct{}), make(chan error, 1)
	routine.Go("service-process-wait-stop", func() {
		select {
		case <-stop:
			_, err := unix.Write(wake, []byte{1, 0, 0, 0, 0, 0, 0, 0})
			triggered <- err
		case <-done:
			triggered <- nil
		}
	})
	ended, err = waitProcessDescriptor(process, wake, pid)
	close(done)
	if triggerErr := <-triggered; triggerErr != nil && err == nil {
		err = fmt.Errorf("cannot wake the wait for service process %d: %w", pid, triggerErr)
	}
	return ended, err
}

// waitProcessDescriptor waits until the pidfd process or the eventfd wake is readable, and answers whether the process ended.
func waitProcessDescriptor(process, wake, pid int) (bool, error) {
	descriptors := []unix.PollFd{{Fd: int32(process), Events: unix.POLLIN}, {Fd: int32(wake), Events: unix.POLLIN}}
	for {
		_, err := unix.Poll(descriptors, -1)
		switch {
		case errors.Is(err, unix.EINTR):
			continue
		case err != nil:
			return false, fmt.Errorf("cannot wait for service process %d: %w", pid, err)
		}
		return descriptors[0].Revents != 0, nil
	}
}

// closeWaitDescriptor closes the descriptor name of the wait for the service process pid, and sets err to the failure of the
// close when the wait has no error of its own.
func closeWaitDescriptor(err *error, pid int, name string, descriptor int) {
	if closeErr := unix.Close(descriptor); closeErr != nil && *err == nil {
		*err = fmt.Errorf("cannot wait for service process %d: close the %s: %w", pid, name, closeErr)
	}
}

// NewSession makes command the leader of a new session with setsid.
func (implementation) NewSession(command *exec.Cmd) error {
	command.SysProcAttr = &syscall.SysProcAttr{Setsid: true}
	return nil
}

// systemError names a system error by its number, `errno <n>`, the form of the system error text of both hosts; an error
// without a number keeps its text.
func systemError(err error) error {
	var errno syscall.Errno
	if errors.As(err, &errno) {
		return fmt.Errorf("errno %d", int(errno))
	}
	return err
}

// ExitedByTermination answers whether the wait status of state is the end by SIGTERM.
func (implementation) ExitedByTermination(state *os.ProcessState) bool {
	status, ok := state.Sys().(syscall.WaitStatus)
	return ok && status.Signaled() && status.Signal() == syscall.SIGTERM
}

// ReadAvailable reads once from the non-blocking descriptor of file: EAGAIN and a read of 0 bytes are the end of what it holds.
func (implementation) ReadAvailable(file *os.File, buffer []byte) (int, error) {
	raw, err := file.SyscallConn()
	if err != nil {
		return 0, err
	}
	var n int
	var readErr error
	if err := raw.Read(func(descriptor uintptr) bool {
		n, readErr = syscall.Read(int(descriptor), buffer)
		return true
	}); err != nil {
		return 0, err
	}
	switch {
	case errors.Is(readErr, syscall.EAGAIN), readErr == nil && n == 0:
		return 0, io.EOF
	case readErr != nil:
		return 0, readErr
	}
	return n, nil
}

// ExitStatus reads the exit of an ended process from the wait status and writes it as `exit status <code>` or `signal <number>`.
func (implementation) ExitStatus(state *os.ProcessState) (string, error) {
	status, ok := state.Sys().(syscall.WaitStatus)
	if !ok {
		return "", fmt.Errorf("process %d: state %T is not a wait status", state.Pid(), state.Sys())
	}
	switch {
	case status.Signaled():
		return fmt.Sprintf("signal %d", int(status.Signal())), nil
	case status.Exited():
		return fmt.Sprintf("exit status %d", status.ExitStatus()), nil
	default:
		return "", fmt.Errorf("process %d has not ended: wait status %#x", state.Pid(), uint32(status))
	}
}

// ConnectService connects to the Unix domain socket of a persistent service at address.
func (implementation) ConnectService(address string) (net.Conn, error) {
	return net.Dial("unix", address)
}

// ReceiveService reads with one recvmsg call, which returns the bytes and the SCM_RIGHTS descriptors that came with them. A
// receive of a Unix domain stream socket ends with the bytes of a message that carries descriptors, so the descriptor belongs to
// the line that holds the last byte that the call returned. A message with more than one descriptor violates the transport: its
// descriptors are closed and the receive fails with errMessageDescriptors.
func (implementation) ReceiveService(conn net.Conn, buffer []byte) (int, *os.File, error) {
	socket, ok := conn.(*net.UnixConn)
	if !ok {
		return 0, nil, fmt.Errorf("the persistent connection is a %T, not a Unix domain socket", conn)
	}
	// The control buffer holds the header and one descriptor; a second descriptor fits as well, so that a count above one is
	// seen rather than cut.
	control := make([]byte, unix.CmsgSpace(2*4))
	read, controlRead, flags, _, err := socket.ReadMsgUnix(buffer, control)
	if err != nil {
		// A failed recvmsg returns the byte count -1, which is no count of received bytes, so the failure gives none.
		return 0, nil, fmt.Errorf("cannot receive from the service: %w", err)
	}
	messages, err := unix.ParseSocketControlMessage(control[:controlRead])
	if err != nil {
		return read, nil, fmt.Errorf("read the control message of the service: %w", err)
	}
	var files []*os.File
	for index := range messages {
		// The connection asks for no other control message than SCM_RIGHTS, so a message of another type carries no descriptor.
		descriptors, err := unix.ParseUnixRights(&messages[index])
		if err != nil {
			continue
		}
		for _, descriptor := range descriptors {
			// ReadMsgUnix receives with MSG_CMSG_CLOEXEC, so the descriptor is closed on exec.
			files = append(files, os.NewFile(uintptr(descriptor), "transfer image"))
		}
	}
	if flags&unix.MSG_CTRUNC != 0 || len(files) > 1 {
		for _, file := range files {
			file.Close()
		}
		return read, nil, errMessageDescriptors
	}
	if len(files) == 0 {
		return read, nil, nil
	}
	return read, files[0], nil
}

// errMessageDescriptors is the violation of a message of a service that carried more than one descriptor.
var errMessageDescriptors = platform.ErrTransportViolation("a message of the service carried more than one descriptor")

// PeerClosedWrite answers true for EPIPE, the write to a socket whose peer closed it, and ECONNRESET, the write to a socket that
// its peer reset.
func (implementation) PeerClosedWrite(err error) bool {
	return errors.Is(err, syscall.EPIPE) || errors.Is(err, syscall.ECONNRESET)
}
