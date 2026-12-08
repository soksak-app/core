//go:build linux

package linux

import (
	"errors"
	"fmt"
	"io"
	"math"
	"net"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"syscall"
	"time"

	"golang.org/x/sys/unix"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

type linux struct{}

func init() { platform.Register(linux{}) }

// EndpointTransport is the Unix socket.
func (linux) EndpointTransport() (string, string) { return "unix", "unix sockets" }

// DialEndpoint connects to the Unix socket at address.
func (linux) DialEndpoint(address string) (net.Conn, error) { return net.Dial("unix", address) }

// ProcessRunning checks with signal 0 whether the process exists. A process of another user (EPERM) is also running. A pid that
// is not positive or exceeds the 32-bit pid of the kernel names no single process: kill(2) sends to a process group or to every
// process for 0 and the negative numbers, and the kernel reads only the lower 32 bits of a larger number.
func (linux) ProcessRunning(pid int) error {
	if pid <= 0 || pid > math.MaxInt32 {
		return fmt.Errorf("process %d is not running: no process has this pid", pid)
	}
	if err := syscall.Kill(pid, 0); err != nil && !errors.Is(err, syscall.EPERM) {
		return fmt.Errorf("process %d is not running: %w", pid, err)
	}
	return nil
}

// Key is the release key of Linux.
func (linux) Key() (string, error) {
	switch runtime.GOARCH {
	case "arm64":
		return "linux-arm64", nil
	case "amd64":
		return "linux-x64", nil
	}
	return "", fmt.Errorf("linux/%s has no platform key", runtime.GOARCH)
}

// WaitProcessEnd waits on a pidfd of the process, which poll reports readable when the process ends, also while it stays a
// zombie, so no timer asks whether it ended. It takes no time limit: the wait ends by the end of the process, or at once when
// the process is absent, for which pidfd_open answers ESRCH.
func (linux) WaitProcessEnd(pid int) (err error) {
	if pid <= 0 || pid > math.MaxInt32 {
		return nil
	}
	process, err := unix.PidfdOpen(pid, 0)
	if errors.Is(err, unix.ESRCH) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("cannot wait for process %d: pidfd_open: %w", pid, err)
	}
	defer func() {
		if closeErr := unix.Close(process); closeErr != nil && err == nil {
			err = fmt.Errorf("cannot wait for process %d: close the pidfd: %w", pid, closeErr)
		}
	}()
	descriptors := []unix.PollFd{{Fd: int32(process), Events: unix.POLLIN}}
	for {
		// A timeout of -1 waits for the end of the process.
		_, err := unix.Poll(descriptors, -1)
		switch {
		case errors.Is(err, unix.EINTR):
			continue
		case err != nil:
			return fmt.Errorf("cannot wait for process %d: poll: %w", pid, err)
		}
		return nil
	}
}

// ServiceProcessExists checks whether pid is the live process that published the persistent service endpoint whose modification
// time is published (docs/spec/persistent-services.md#endpoint-publisher). It reads the process from the process table of Linux,
// /proc (proc(5)), through a descriptor of the folder /proc/<pid>, so both files that it reads describe one process: a read
// through the folder of a process that ended answers ESRCH, also after another process received the pid. A pid that the table
// does not list has ended, and so has a process that it lists as a zombie (Z) or dead (X), or with the flag PF_EXITING, which the
// kernel sets when the process begins its exit; a process of another user did not publish the endpoint, because the service runs
// as the user of the host, and a folder or a file that the kernel refuses to open for this user (the mount option hidepid)
// describes such a process. The owner is the effective user of the Uid line of status, which stays the user of the process also
// when the process is not dumpable and its folder belongs to root. The start time is field 22 of stat, the clock ticks from the
// boot, added to the boot time; a process that started later than published received the pid after the publisher ended. The
// field counts whole ticks, so a process that started in the tick of the publication counts as started before it: a service
// publishes within milliseconds of its start, while a pid reused in that tick needs the publisher to end and the pid to return
// within it. The kernel stamps the modification time of a file with its coarse clock, which holds the time of its last update by
// the timer interrupt, so published lies before the write by up to one interval of that clock (the resolution of
// CLOCK_REALTIME_COARSE, 4 ms at 250 Hz) and by more when the interrupt is late (4.48 ms under full CPU load). The start therefore
// counts as not later than the publication while it is not later than published plus one clock tick of the start time, the same
// 10 ms in which a reused pid needs the publisher to end and the pid to return. It is an error when the table cannot be read.
func (linux) ServiceProcessExists(pid int, published time.Time) (exists bool, err error) {
	if pid <= 0 || pid > math.MaxInt32 {
		return false, nil
	}
	folderPath := fmt.Sprintf("/proc/%d", pid)
	folder, err := unix.Open(folderPath, unix.O_RDONLY|unix.O_DIRECTORY|unix.O_CLOEXEC, 0)
	if processAbsentOrRefused(err) {
		return false, nil
	}
	if err != nil {
		return false, fmt.Errorf("cannot inspect service process %d: %s: %w", pid, folderPath, err)
	}
	defer func() {
		if closeErr := unix.Close(folder); closeErr != nil && err == nil {
			exists, err = false, fmt.Errorf("cannot inspect service process %d: close %s: %w", pid, folderPath, closeErr)
		}
	}()
	stat, found, err := readProcessFile(pid, folder, folderPath, "stat")
	if err != nil || !found {
		return false, err
	}
	status, found, err := readProcessFile(pid, folder, folderPath, "status")
	if err != nil || !found {
		return false, err
	}
	statPath := folderPath + "/stat"
	// The command name of field 2 is in parentheses and may hold spaces and parentheses, so the fields after it start after its
	// last closing parenthesis; fields[0] is field 3, the state, which the read of field 22 shows to exist.
	end := strings.LastIndexByte(stat, ')')
	if end < 0 {
		return false, fmt.Errorf("cannot inspect service process %d: %s has no command field", pid, statPath)
	}
	fields := strings.Fields(stat[end+1:])
	field := func(number int) (uint64, error) {
		if number-3 >= len(fields) {
			return 0, fmt.Errorf("cannot inspect service process %d: %s has no field %d", pid, statPath, number)
		}
		value, err := strconv.ParseUint(fields[number-3], 10, 64)
		if err != nil {
			return 0, fmt.Errorf("cannot inspect service process %d: field %d of %s: %w", pid, number, statPath, err)
		}
		return value, nil
	}
	flags, err := field(9)
	if err != nil {
		return false, err
	}
	ticks, err := field(22)
	if err != nil {
		return false, err
	}
	owner, err := effectiveUser(pid, status, folderPath+"/status")
	if err != nil {
		return false, err
	}
	boot, err := bootTime(pid)
	if err != nil {
		return false, err
	}
	started := boot.Add(time.Duration(ticks/clockTicks)*time.Second + time.Duration(ticks%clockTicks)*time.Second/clockTicks)
	ended := fields[0] == "Z" || fields[0] == "X" || fields[0] == "x" || flags&pfExiting != 0
	return owner == uint64(os.Geteuid()) && !ended && !started.After(published.Add(time.Second/clockTicks)), nil
}

// pfExiting is PF_EXITING of <linux/sched.h>, which golang.org/x/sys/unix does not declare: the process is in its exit.
const pfExiting = 0x4

// clockTicks is the number of clock ticks per second of the start times in /proc, USER_HZ, which the kernel fixes at 100 for user
// space on every architecture that Linux supports (sysconf(_SC_CLK_TCK) answers it); Go has no sysconf without cgo.
const clockTicks = 100

// processAbsentOrRefused reports whether err of a file of /proc/<pid> means that the table does not list the process (ENOENT,
// ESRCH) or that the kernel refuses to describe it to this user (EACCES, EPERM).
func processAbsentOrRefused(err error) bool {
	return errors.Is(err, unix.ENOENT) || errors.Is(err, unix.ESRCH) || errors.Is(err, unix.EACCES) || errors.Is(err, unix.EPERM)
}

// readProcessFile reads the file name of the folder of the process pid. A process that the table no longer lists, or that the
// kernel refuses to describe, is not found.
func readProcessFile(pid, folder int, folderPath, name string) (text string, found bool, err error) {
	path := folderPath + "/" + name
	descriptor, err := unix.Openat(folder, name, unix.O_RDONLY|unix.O_CLOEXEC, 0)
	if processAbsentOrRefused(err) {
		return "", false, nil
	}
	if err != nil {
		return "", false, fmt.Errorf("cannot inspect service process %d: %s: %w", pid, path, err)
	}
	file := os.NewFile(uintptr(descriptor), path)
	defer func() {
		if closeErr := file.Close(); closeErr != nil && err == nil {
			text, found, err = "", false, fmt.Errorf("cannot inspect service process %d: close %s: %w", pid, path, closeErr)
		}
	}()
	content, err := io.ReadAll(file)
	if processAbsentOrRefused(err) {
		return "", false, nil
	}
	if err != nil {
		return "", false, fmt.Errorf("cannot inspect service process %d: %s: %w", pid, path, err)
	}
	return string(content), true, nil
}

// effectiveUser reads the effective user, the second number of the Uid line, from the status file at path.
func effectiveUser(pid int, status, path string) (uint64, error) {
	for _, line := range strings.Split(status, "\n") {
		if value, found := strings.CutPrefix(line, "Uid:"); found {
			users := strings.Fields(value)
			if len(users) < 2 {
				return 0, fmt.Errorf("cannot inspect service process %d: the Uid line of %s has no effective user", pid, path)
			}
			user, err := strconv.ParseUint(users[1], 10, 32)
			if err != nil {
				return 0, fmt.Errorf("cannot inspect service process %d: the Uid line of %s: %w", pid, path, err)
			}
			return user, nil
		}
	}
	return 0, fmt.Errorf("cannot inspect service process %d: %s has no Uid line", pid, path)
}

// bootTime is the time of the boot of the system on the system clock: CLOCK_REALTIME less CLOCK_BOOTTIME, the time since the
// boot that the start times of /proc count.
func bootTime(pid int) (time.Time, error) {
	var now, sinceBoot unix.Timespec
	if err := unix.ClockGettime(unix.CLOCK_REALTIME, &now); err != nil {
		return time.Time{}, fmt.Errorf("cannot inspect service process %d: the system clock cannot be read: %w", pid, err)
	}
	if err := unix.ClockGettime(unix.CLOCK_BOOTTIME, &sinceBoot); err != nil {
		return time.Time{}, fmt.Errorf("cannot inspect service process %d: the boot clock cannot be read: %w", pid, err)
	}
	return time.Unix(now.Sec, now.Nsec).Add(-time.Duration(sinceBoot.Nano())), nil
}

// MonotonicNanos reads CLOCK_MONOTONIC.
func (linux) MonotonicNanos() (uint64, error) {
	var now unix.Timespec
	if err := unix.ClockGettime(unix.CLOCK_MONOTONIC, &now); err != nil {
		return 0, fmt.Errorf("the monotonic clock cannot be read: %w", err)
	}
	return uint64(now.Sec)*1_000_000_000 + uint64(now.Nsec), nil
}

// TryLockFile takes flock(LOCK_EX|LOCK_NB) on the file, the lock that the host takes. A lock held by another open file is
// reported as false, not as an error.
func (linux) TryLockFile(file *os.File) (bool, error) {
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
func (linux) LockFile(file *os.File) error {
	if err := unix.Flock(int(file.Fd()), unix.LOCK_EX); err != nil {
		return fmt.Errorf("%s cannot be locked: %w", file.Name(), err)
	}
	return nil
}

// PrepareLogDirectory creates the missing event-log directories with private access and restricts the final directory to mode 0700.
func (linux) PrepareLogDirectory(path string) error {
	if err := os.MkdirAll(path, 0o700); err != nil {
		return err
	}
	return os.Chmod(path, 0o700)
}

// CreateLogFile creates a new event-log file for appending with private access (mode 0600).
func (linux) CreateLogFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_APPEND|os.O_WRONLY, 0o600)
}

// AppendLogFile opens an event-log file for appending, creating it with private access when absent.
func (linux) AppendLogFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
}

// CreateReplacementFile creates a new file with a unique name beside path with private access: os.CreateTemp creates it with
// mode 0600. A failure names path.
func (linux) CreateReplacementFile(path string) (*os.File, error) {
	file, err := os.CreateTemp(filepath.Dir(path), "."+filepath.Base(path)+".*")
	if err != nil {
		return nil, platform.FileError(path, err)
	}
	return file, nil
}

// ReplaceFile moves the file at from over the file at to with rename(2), which replaces the name in one step while an open of the
// earlier file keeps reading it.
func (linux) ReplaceFile(from, to string) error {
	return os.Rename(from, to)
}

// OpenSharedFile opens the file at path for reading; an open file does not keep it from being replaced or removed.
func (linux) OpenSharedFile(path string) (*os.File, error) {
	return os.Open(path)
}

// OpenIndexFile opens or creates the index of an event file with mode 0600; an open file does not keep it from being renamed.
func (linux) OpenIndexFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
}

// OpenProcessLockFile opens or creates the configuration ownership lock with private access (mode 0600).
func (linux) OpenProcessLockFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
}

func (linux) OpenAgentSetupLockFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE|unix.O_NOFOLLOW|unix.O_NONBLOCK, 0o600)
}

// ReadOnlyVolume reads the flags of the file system of the path; MS_RDONLY has the value of the kernel's ST_RDONLY, which the
// package unix does not define.
func (linux) ReadOnlyVolume(path string) (bool, error) {
	var stat unix.Statfs_t
	if err := unix.Statfs(path, &stat); err != nil {
		return false, &os.PathError{Op: "statfs", Path: path, Err: err}
	}
	return stat.Flags&unix.MS_RDONLY != 0, nil
}

// RegisteredSok accepts every sok: Linux has no application bundle, so the running sok is registered as it is.
func (linux) RegisteredSok(string) error { return nil }

// ReplaceProcess runs execve.
func (linux) ReplaceProcess(path string, args, env []string) error {
	return unix.Exec(path, args, env)
}

// UserPath is nil: the login shells of Linux read the startup files that the user PATH registration edits.
func (linux) UserPath() error { return nil }

// HomeVariable is HOME, the home of the person on this system.
func (linux) HomeVariable() string { return "HOME" }

// UserPathVariable is nil: the login shells read the user PATH registration from startup files.
func (linux) UserPathVariable() platform.UserPathVariable { return nil }

// OwnsFolder compares the owner that lstat reads with the effective uid.
func (linux) OwnsFolder(path string) (bool, error) {
	var stat unix.Stat_t
	if err := unix.Lstat(path, &stat); err != nil {
		return false, &os.PathError{Op: "lstat", Path: path, Err: err}
	}
	return int(stat.Uid) == os.Geteuid(), nil
}

// UserConfigFolder is the folder of the user configuration of the XDG Base Directory Specification: XDG_CONFIG_HOME of the login
// shell when it is an absolute path, else ~/.config.
func (linux) UserConfigFolder(home string, variables map[string]string) (string, error) {
	if folder := variables["XDG_CONFIG_HOME"]; filepath.IsAbs(folder) {
		return folder, nil
	}
	// default: the specification ignores an XDG_CONFIG_HOME that is missing, empty or relative.
	return filepath.Join(home, ".config"), nil
}

// ExecutableFile reports whether the file is a regular file with an execute bit, as the process execution of the system requires. The
// mode of the file holds the bit, so the answer has no error.
func (linux) ExecutableFile(_ string, info os.FileInfo) (bool, error) {
	return info.Mode().IsRegular() && info.Mode().Perm()&0o111 != 0, nil
}

// ProgramName is the base name of the path: a program file of Unix has no extension of its kind.
func (linux) ProgramName(path string) (string, error) {
	return filepath.Base(path), nil
}

// ProgramFile is the declared path itself: macOS and Linux start an executable by its name without an extension
// (docs/spec/sidecars.md#executable-file).
func (linux) ProgramFile(declared string) string { return declared }

// URLPath is the path itself: a file: URL of a unix system writes the path of the file (docs/spec/installation.md#file-urls).
func (linux) URLPath(path string) (string, error) { return path, nil }

// LocalPath is the path of the URL itself: a file: URL of a unix system writes the path of the file.
func (linux) LocalPath(urlPath string) (string, error) { return urlPath, nil }

// ProgramFileNames is the name alone: a program file of Unix has no extension of its kind.
func (linux) ProgramFileNames(name string) ([]string, error) {
	return []string{name}, nil
}
