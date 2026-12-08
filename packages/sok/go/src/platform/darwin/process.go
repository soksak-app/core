//go:build darwin

package darwin

import (
	"errors"
	"fmt"
	"math"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"syscall"
	"time"

	"golang.org/x/sys/unix"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

type darwin struct{}

func init() { platform.Register(darwin{}) }

// EndpointTransport is the Unix socket.
func (darwin) EndpointTransport() (string, string) { return "unix", "unix sockets" }

// DialEndpoint connects to the Unix socket at address.
func (darwin) DialEndpoint(address string) (net.Conn, error) { return net.Dial("unix", address) }

// ProcessRunning checks with signal 0 whether the process exists. A process of another user (EPERM) is also running.
func (darwin) ProcessRunning(pid int) error {
	if err := syscall.Kill(pid, 0); err != nil && !errors.Is(err, syscall.EPERM) {
		return fmt.Errorf("process %d is not running: %w", pid, err)
	}
	return nil
}

// Key is the release key of macOS.
func (darwin) Key() (string, error) {
	switch runtime.GOARCH {
	case "arm64":
		return "darwin-arm64", nil
	case "amd64":
		return "darwin-x64", nil
	}
	return "", fmt.Errorf("darwin/%s has no platform key", runtime.GOARCH)
}

// ExtractBundle extracts the zip with ditto, which keeps the modes and the signature of the bundle.
func (darwin) ExtractBundle(zipped, folder string) error {
	if output, err := exec.Command("ditto", "-x", "-k", zipped, folder).CombinedOutput(); err != nil {
		return fmt.Errorf("ditto: %w: %s", err, strings.TrimSpace(string(output)))
	}
	return nil
}

// WaitProcessEnd waits with the kernel notification of the end of a process, so no timer asks whether it ended. It takes
// no time limit: the wait ends by the exit event, or at once when the process is absent.
func (darwin) WaitProcessEnd(pid int) error {
	if pid <= 0 {
		return nil
	}
	queue, err := syscall.Kqueue()
	if err != nil {
		return fmt.Errorf("cannot wait for process %d: kqueue: %w", pid, err)
	}
	defer syscall.Close(queue)
	change := syscall.Kevent_t{Ident: uint64(pid), Filter: syscall.EVFILT_PROC, Flags: syscall.EV_ADD | syscall.EV_ONESHOT, Fflags: syscall.NOTE_EXIT}
	events := make([]syscall.Kevent_t, 1)
	for {
		// A nil timeout waits for the event.
		_, err := syscall.Kevent(queue, []syscall.Kevent_t{change}, events, nil)
		switch {
		case err == syscall.EINTR:
			continue
		case err == syscall.ESRCH:
			return nil
		case err != nil:
			return fmt.Errorf("cannot wait for process %d: %w", pid, err)
		case events[0].Flags&syscall.EV_ERROR != 0:
			if events[0].Data == int64(syscall.ESRCH) {
				return nil
			}
			return fmt.Errorf("cannot wait for process %d: %w", pid, syscall.Errno(events[0].Data))
		}
		return nil
	}
}

// CopyBundle copies with ditto, which keeps the modes and the signature of the bundle.
func (darwin) CopyBundle(source, destination string) error {
	if output, err := exec.Command("ditto", source, destination).CombinedOutput(); err != nil {
		return fmt.Errorf("ditto: %w: %s", err, strings.TrimSpace(string(output)))
	}
	return nil
}

// OpenApplication starts a new instance with open -n; open -g keeps the new instance in the background.
func (darwin) OpenApplication(bundle string, arguments []string, activate bool) error {
	command := []string{"-n", bundle}
	if !activate {
		command = append([]string{"-g"}, command...)
	}
	if len(arguments) > 0 {
		command = append(command, "--args")
		command = append(command, arguments...)
	}
	if output, err := exec.Command("open", command...).CombinedOutput(); err != nil {
		return fmt.Errorf("open: %w: %s", err, strings.TrimSpace(string(output)))
	}
	return nil
}

// MonotonicNanos reads CLOCK_UPTIME_RAW, which is mach_absolute_time in nanoseconds: the clock of sp_mono_ns.
func (darwin) MonotonicNanos() (uint64, error) {
	var now unix.Timespec
	if err := unix.ClockGettime(unix.CLOCK_UPTIME_RAW, &now); err != nil {
		return 0, fmt.Errorf("the monotonic clock cannot be read: %w", err)
	}
	return uint64(now.Sec)*1_000_000_000 + uint64(now.Nsec), nil
}

// TryLockFile takes flock(LOCK_EX|LOCK_NB) on the file, the lock that the host takes. A lock held by another open file is
// reported as false, not as an error.
func (darwin) TryLockFile(file *os.File) (bool, error) {
	err := unix.Flock(int(file.Fd()), unix.LOCK_EX|unix.LOCK_NB)
	if errors.Is(err, unix.EWOULDBLOCK) {
		return false, nil
	}
	if err != nil {
		return false, platform.FileError(file.Name(), err)
	}
	return true, nil
}

// LockFile takes flock(LOCK_EX) on the file, which excludes the other open files of the same file in every process.
func (darwin) LockFile(file *os.File) error {
	if err := unix.Flock(int(file.Fd()), unix.LOCK_EX); err != nil {
		return fmt.Errorf("%s cannot be locked: %w", file.Name(), err)
	}
	return nil
}

// IsBundle reports a folder whose name ends in .app and that holds the regular file Contents/Info.plist.
func (darwin) IsBundle(path string) (bool, error) {
	if !strings.HasSuffix(path, ".app") {
		return false, nil
	}
	info, err := os.Stat(filepath.Join(path, "Contents", "Info.plist"))
	if errors.Is(err, os.ErrNotExist) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return info.Mode().IsRegular(), nil
}

// ExecutableBundle is the bundle `<name>.app` whose Contents/MacOS holds the executable.
func (darwin) ExecutableBundle(executable string) (string, error) {
	macos := filepath.Dir(executable)
	contents := filepath.Dir(macos)
	bundle := filepath.Dir(contents)
	if filepath.Base(macos) != "MacOS" || filepath.Base(contents) != "Contents" || !strings.HasSuffix(bundle, ".app") {
		return "", nil
	}
	return bundle, nil
}

// BundleVersion reads CFBundleShortVersionString of the Info.plist of the bundle.
func (darwin) BundleVersion(bundle string) (string, error) {
	output, err := exec.Command("plutil", "-extract", "CFBundleShortVersionString", "raw", "-o", "-", filepath.Join(bundle, "Contents", "Info.plist")).Output()
	if err != nil {
		return "", fmt.Errorf("the version of %s cannot be read: %w", filepath.Base(bundle), err)
	}
	return strings.TrimSpace(string(output)), nil
}

// PrepareLogDirectory creates the missing event-log directories with private access and restricts the final directory to mode 0700.
func (darwin) PrepareLogDirectory(path string) error {
	if err := os.MkdirAll(path, 0o700); err != nil {
		return err
	}
	return os.Chmod(path, 0o700)
}

// CreateLogFile creates a new event-log file for appending with private access (mode 0600).
func (darwin) CreateLogFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_APPEND|os.O_WRONLY, 0o600)
}

// AppendLogFile opens an event-log file for appending, creating it with private access when absent.
func (darwin) AppendLogFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
}

// CreateReplacementFile creates a new file with a unique name beside path with private access: os.CreateTemp creates it with
// mode 0600. A failure names path.
func (darwin) CreateReplacementFile(path string) (*os.File, error) {
	file, err := os.CreateTemp(filepath.Dir(path), "."+filepath.Base(path)+".*")
	if err != nil {
		return nil, platform.FileError(path, err)
	}
	return file, nil
}

// ReplaceFile moves the file at from over the file at to with rename(2), which replaces the name in one step while an open of the
// earlier file keeps reading it.
func (darwin) ReplaceFile(from, to string) error {
	return os.Rename(from, to)
}

// OpenSharedFile opens the file at path for reading; an open file does not keep it from being replaced or removed.
func (darwin) OpenSharedFile(path string) (*os.File, error) {
	return os.Open(path)
}

// OpenIndexFile opens or creates the index of an event file with mode 0600; an open file does not keep it from being renamed.
func (darwin) OpenIndexFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
}

// OpenProcessLockFile opens or creates the configuration ownership lock with private access (mode 0600).
func (darwin) OpenProcessLockFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
}

func (darwin) OpenAgentSetupLockFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE|unix.O_NOFOLLOW|unix.O_NONBLOCK, 0o600)
}

// ReadOnlyVolume reads the flags of the file system of the path; MNT_RDONLY is the read-only mount of a disk image or of the
// translocated copy of a downloaded application.
func (darwin) ReadOnlyVolume(path string) (bool, error) {
	var stat unix.Statfs_t
	if err := unix.Statfs(path, &stat); err != nil {
		return false, &os.PathError{Op: "statfs", Path: path, Err: err}
	}
	return stat.Flags&unix.MNT_RDONLY != 0, nil
}

// RegisteredSok requires the sok of an application bundle, in Contents/MacOS of a folder whose name ends in .app.
func (darwin) RegisteredSok(path string) error {
	macos := filepath.Dir(path)
	contents := filepath.Dir(macos)
	if filepath.Base(macos) != "MacOS" || filepath.Base(contents) != "Contents" || !strings.HasSuffix(filepath.Base(filepath.Dir(contents)), ".app") {
		return fmt.Errorf("the running sok, %s, is not the sok of an application bundle", path)
	}
	return nil
}

// ReplaceProcess runs execve.
func (darwin) ReplaceProcess(path string, args, env []string) error {
	return unix.Exec(path, args, env)
}

// UserPath is nil: the login shells of macOS read the startup files that the user PATH registration edits.
func (darwin) UserPath() error { return nil }

// HomeVariable is HOME, the home of the person on this system.
func (darwin) HomeVariable() string { return "HOME" }

// UserPathVariable is nil: the login shells read the user PATH registration from startup files.
func (darwin) UserPathVariable() platform.UserPathVariable { return nil }

// OwnsFolder compares the owner that lstat reads with the effective uid.
func (darwin) OwnsFolder(path string) (bool, error) {
	var stat unix.Stat_t
	if err := unix.Lstat(path, &stat); err != nil {
		return false, &os.PathError{Op: "lstat", Path: path, Err: err}
	}
	return int(stat.Uid) == os.Geteuid(), nil
}

// UserConfigFolder is the folder of the user configuration of macOS, ~/Library/Application Support.
func (darwin) UserConfigFolder(home string, _ map[string]string) (string, error) {
	return filepath.Join(home, "Library", "Application Support"), nil
}

// ServiceProcessExists checks whether pid is the live process that published the persistent service endpoint whose modification
// time is published (docs/spec/persistent-services.md#endpoint-publisher). It reads the process from the process table of the
// kern.proc.pid sysctl. A pid that the table does not list has ended; a zombie has ended too, as a spawn that was not waited for
// stays one (V5-106), and so has a process in its exit (P_WEXIT), which the table lists after its exit event and before it is a
// zombie; a process of another user did not publish the endpoint, because the service runs as the user of the host;
// and a process that started later than published received the pid after the publisher ended. It is an error when the table
// cannot be read.
func (darwin) ServiceProcessExists(pid int, published time.Time) (bool, error) {
	if pid <= 0 || pid > math.MaxInt32 {
		return false, nil
	}
	processes, err := unix.SysctlKinfoProcSlice("kern.proc.pid", pid)
	if err != nil {
		var errno syscall.Errno
		if errors.As(err, &errno) {
			return false, fmt.Errorf("cannot inspect service process %d: errno %d", pid, int(errno))
		}
		return false, fmt.Errorf("cannot inspect service process %d: %w", pid, err)
	}
	if len(processes) == 0 {
		return false, nil
	}
	process := processes[0].Proc
	started := time.Unix(process.P_starttime.Sec, int64(process.P_starttime.Usec)*int64(time.Microsecond))
	owned := processes[0].Eproc.Ucred.Uid == uint32(os.Geteuid())
	return owned && process.P_stat != sZomb && process.P_flag&pWExit == 0 && !started.After(published), nil
}

// sZomb and pWExit are SZOMB and P_WEXIT of <sys/proc.h>, which golang.org/x/sys/unix does not declare: the process is a zombie,
// and the process is in its exit.
const (
	sZomb  = 5
	pWExit = 0x2000
)

// ExecutableFile reports whether the file is a regular file with an execute bit, as the process execution of the system requires. The
// mode of the file holds the bit, so the answer has no error.
func (darwin) ExecutableFile(_ string, info os.FileInfo) (bool, error) {
	return info.Mode().IsRegular() && info.Mode().Perm()&0o111 != 0, nil
}

// ProgramName is the base name of the path: a program file of Unix has no extension of its kind.
func (darwin) ProgramName(path string) (string, error) {
	return filepath.Base(path), nil
}

// ProgramFile is the declared path itself: macOS and Linux start an executable by its name without an extension
// (docs/spec/sidecars.md#executable-file).
func (darwin) ProgramFile(declared string) string { return declared }

// URLPath is the path itself: a file: URL of a unix system writes the path of the file (docs/spec/installation.md#file-urls).
func (darwin) URLPath(path string) (string, error) { return path, nil }

// LocalPath is the path of the URL itself: a file: URL of a unix system writes the path of the file.
func (darwin) LocalPath(urlPath string) (string, error) { return urlPath, nil }

// ProgramFileNames is the name alone: a program file of Unix has no extension of its kind.
func (darwin) ProgramFileNames(name string) ([]string, error) {
	return []string{name}, nil
}
