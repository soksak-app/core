//go:build windows

package windows

import (
	"errors"
	"fmt"
	"math"
	"math/rand/v2"
	"net"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"syscall"
	"time"
	"unicode/utf16"
	"unsafe"

	sys "golang.org/x/sys/windows"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// windows is the Windows implementation. volumeFlags answers the flags of the file system of the volume that holds a path, which the
// implementation of the system reads with GetVolumeInformationW; a test of the judgement of a read-only volume gives a query of its
// own, because a user without administrator rights cannot mount a read-only volume on Windows.
type windows struct {
	volumeFlags func(path string) (uint32, error)
}

func init() { platform.Register(windows{volumeFlags: systemVolumeFlags}) }

// processAccess is the access that the process checks ask for: the creation time and the exit code, and the wait for the end.
const processAccess = sys.PROCESS_QUERY_LIMITED_INFORMATION | sys.SYNCHRONIZE

// openProcess opens the process pid with access. A pid that names no process is reported as absent with a nil error; Windows answers
// ERROR_INVALID_PARAMETER for it.
func openProcess(pid int, access uint32) (handle sys.Handle, present bool, err error) {
	if pid <= 0 || pid > math.MaxUint32 {
		return 0, false, nil
	}
	handle, err = sys.OpenProcess(access, false, uint32(pid))
	if errors.Is(err, sys.ERROR_INVALID_PARAMETER) {
		return 0, false, nil
	}
	if err != nil {
		return 0, false, err
	}
	return handle, true, nil
}

// ended reports whether the opened process ended, from the state of its process object.
func ended(handle sys.Handle) (bool, error) {
	event, err := sys.WaitForSingleObject(handle, 0)
	if err != nil {
		return false, err
	}
	switch event {
	case sys.WAIT_OBJECT_0:
		return true, nil
	case uint32(sys.WAIT_TIMEOUT):
		return false, nil
	}
	return false, fmt.Errorf("WaitForSingleObject returned %#x", event)
}

// ProcessRunning opens the process and reads whether its process object is signaled, which Windows sets at the end of the process.
// A process that the user may not open (ERROR_ACCESS_DENIED), such as one of another user, exists and is running, as EPERM of
// signal 0 is on the other systems.
// EndpointTransport is the named pipe.
func (windows) EndpointTransport() (string, string) { return "pipe", "named pipes" }

// DialEndpoint opens the named pipe at address (docs/spec/endpoint.md#transport).
func (windows) DialEndpoint(address string) (net.Conn, error) { return DialPipe(address) }

func (windows) ProcessRunning(pid int) error {
	handle, present, err := openProcess(pid, processAccess)
	if errors.Is(err, sys.ERROR_ACCESS_DENIED) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("process %d is not running: %w", pid, err)
	}
	if !present {
		return fmt.Errorf("process %d is not running: no process has the identifier", pid)
	}
	defer sys.CloseHandle(handle)
	done, err := ended(handle)
	if err != nil {
		return fmt.Errorf("process %d is not running: %w", pid, err)
	}
	if done {
		return fmt.Errorf("process %d is not running: the process ended", pid)
	}
	return nil
}

// Key is the release key of Windows.
func (windows) Key() (string, error) {
	switch runtime.GOARCH {
	case "arm64":
		return "windows-arm64", nil
	case "amd64":
		return "windows-x64", nil
	}
	return "", fmt.Errorf("windows/%s has no platform key", runtime.GOARCH)
}

// WaitProcessEnd waits for the process object of pid, which Windows signals at the end of the process, so no timer asks whether it
// ended. It takes no time limit: the wait ends by the end of the process, or at once when no process has the identifier.
func (windows) WaitProcessEnd(pid int) error {
	handle, present, err := openProcess(pid, sys.SYNCHRONIZE)
	if err != nil {
		return fmt.Errorf("cannot wait for process %d: %w", pid, err)
	}
	if !present {
		return nil
	}
	defer sys.CloseHandle(handle)
	event, err := sys.WaitForSingleObject(handle, sys.INFINITE)
	if err != nil {
		return fmt.Errorf("cannot wait for process %d: %w", pid, err)
	}
	if event != sys.WAIT_OBJECT_0 {
		return fmt.Errorf("cannot wait for process %d: WaitForSingleObject returned %#x", pid, event)
	}
	return nil
}

// ServiceProcessExists checks whether pid is the live process that published the persistent service endpoint whose modification
// time is published (docs/spec/persistent-services.md#endpoint-publisher). A pid that names no process has ended, and so has a process
// whose process object is signaled, which a handle of another process keeps after the end; a process that the user may not open,
// or whose token names another user, did not publish the endpoint, because the service runs as the user of the host; and a process
// that started later than published received the pid after the publisher ended. It is an error when the process cannot be read.
func (windows) ServiceProcessExists(pid int, published time.Time) (bool, error) {
	handle, present, err := openProcess(pid, processAccess)
	if errors.Is(err, sys.ERROR_ACCESS_DENIED) {
		return false, nil
	}
	if err != nil {
		return false, fmt.Errorf("cannot inspect service process %d: %w", pid, err)
	}
	if !present {
		return false, nil
	}
	defer sys.CloseHandle(handle)
	done, err := ended(handle)
	if err != nil {
		return false, fmt.Errorf("cannot inspect service process %d: %w", pid, err)
	}
	if done {
		return false, nil
	}
	owned, err := ownedByUser(handle)
	if err != nil {
		return false, fmt.Errorf("cannot inspect service process %d: %w", pid, err)
	}
	var creation, exit, kernel, user sys.Filetime
	if err := sys.GetProcessTimes(handle, &creation, &exit, &kernel, &user); err != nil {
		return false, fmt.Errorf("cannot inspect service process %d: GetProcessTimes: %w", pid, err)
	}
	started := time.Unix(0, creation.Nanoseconds())
	return owned && !started.After(published), nil
}

// ownedByUser reports whether the token of the opened process names the user of this process. A token that the user may not open
// belongs to another user.
func ownedByUser(handle sys.Handle) (bool, error) {
	var token sys.Token
	err := sys.OpenProcessToken(handle, sys.TOKEN_QUERY, &token)
	if errors.Is(err, sys.ERROR_ACCESS_DENIED) {
		return false, nil
	}
	if err != nil {
		return false, fmt.Errorf("OpenProcessToken: %w", err)
	}
	defer token.Close()
	owner, err := token.GetTokenUser()
	if err != nil {
		return false, fmt.Errorf("the user of the process token: %w", err)
	}
	current, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return false, fmt.Errorf("the user of this process: %w", err)
	}
	return sys.EqualSid(owner.User.Sid, current.User.Sid), nil
}

// MonotonicNanos reads the interrupt time of the system without the time that the machine slept, in nanoseconds:
// QueryUnbiasedInterruptTimePrecise, whose unit is 100 ns, the clock of `mono_ns` that the hosts read on Windows.
func (windows) MonotonicNanos() (uint64, error) {
	if err := procQueryUnbiasedInterruptTimePrecise.Find(); err != nil {
		return 0, fmt.Errorf("the monotonic clock cannot be read: %w", err)
	}
	var units uint64
	// QueryUnbiasedInterruptTimePrecise returns void and sets no last error, so the value that it writes to units is its one
	// result, which the checks below read.
	procQueryUnbiasedInterruptTimePrecise.Call(uintptr(unsafe.Pointer(&units)))
	if units == 0 {
		return 0, errors.New("the monotonic clock cannot be read: it returned zero")
	}
	if units > math.MaxUint64/100 {
		return 0, fmt.Errorf("the monotonic clock cannot be read: %d units of 100 ns exceed the nanoseconds of uint64", units)
	}
	return units * 100, nil
}

var procQueryUnbiasedInterruptTimePrecise = sys.NewLazySystemDLL("kernelbase.dll").NewProc("QueryUnbiasedInterruptTimePrecise")

// lockFile takes LockFileEx with the flags on every byte of the file, the range that File::lock of the Rust standard library
// takes, so the lock of each language excludes the other.
func lockFile(file *os.File, flags uint32) error {
	var overlapped sys.Overlapped
	return sys.LockFileEx(sys.Handle(file.Fd()), sys.LOCKFILE_EXCLUSIVE_LOCK|flags, 0, math.MaxUint32, math.MaxUint32, &overlapped)
}

// processLockOffset is the one byte of the process lock that the hosts lock (docs/spec/endpoint.md#discovery): a lock of LockFileEx
// refuses the reads and writes of other opens in its range, so the lock covers a byte after the end of any content and a command that
// finds the lock held still reads the owner that the file names.
const processLockOffset = 1<<63 - 2

// TryLockFile takes an exclusive LockFileEx on the byte of the process lock without waiting. A lock held by another open file is
// reported as false, not as an error.
func (windows) TryLockFile(file *os.File) (bool, error) {
	overlapped := sys.Overlapped{Offset: uint32(processLockOffset & 0xFFFFFFFF), OffsetHigh: uint32(processLockOffset >> 32)}
	err := sys.LockFileEx(sys.Handle(file.Fd()), sys.LOCKFILE_EXCLUSIVE_LOCK|sys.LOCKFILE_FAIL_IMMEDIATELY, 0, 1, 0, &overlapped)
	if errors.Is(err, sys.ERROR_LOCK_VIOLATION) {
		return false, nil
	}
	if err != nil {
		return false, platform.FileError(file.Name(), err)
	}
	return true, nil
}

// LockFile takes an exclusive LockFileEx on the file and waits until it holds it, which excludes the other open files of the same
// file in every process. Windows releases the lock when the file is closed or the process ends.
func (windows) LockFile(file *os.File) error {
	if err := lockFile(file, 0); err != nil {
		return fmt.Errorf("%s cannot be locked: %w", file.Name(), err)
	}
	return nil
}

// privateDescriptor is the security descriptor that gives the user of this process full access and nobody else any: a protected
// access list with one entry, so no entry of the parent folder is inherited. inherit lets the entries of a folder pass to the files
// and folders that are created in it. It is the access of mode 0700 and 0600 on the other systems.
func privateDescriptor(inherit bool) (*sys.SECURITY_DESCRIPTOR, error) {
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return nil, fmt.Errorf("the user of this process: %w", err)
	}
	flags := ""
	if inherit {
		flags = "OICI"
	}
	descriptor, err := sys.SecurityDescriptorFromString(fmt.Sprintf("D:P(A;%s;FA;;;%s)", flags, user.User.Sid.String()))
	if err != nil {
		return nil, fmt.Errorf("the private security descriptor: %w", err)
	}
	return descriptor, nil
}

// PrepareLogDirectory creates the missing event-log directories with private access and restricts the final directory to the user of
// this process, as mode 0700 does on the other systems.
func (windows) PrepareLogDirectory(path string) error {
	descriptor, err := privateDescriptor(true)
	if err != nil {
		return &os.PathError{Op: "mkdir", Path: path, Err: err}
	}
	if err := createPrivateDirectories(path, descriptor); err != nil {
		return err
	}
	dacl, _, err := descriptor.DACL()
	if err != nil {
		return &os.PathError{Op: "chmod", Path: path, Err: err}
	}
	information := sys.SECURITY_INFORMATION(sys.DACL_SECURITY_INFORMATION | sys.PROTECTED_DACL_SECURITY_INFORMATION)
	if err := sys.SetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, information, nil, nil, dacl, nil); err != nil {
		return &os.PathError{Op: "chmod", Path: path, Err: err}
	}
	return nil
}

// createPrivateDirectories creates path and its missing parents with the descriptor, as os.MkdirAll does with a mode.
func createPrivateDirectories(path string, descriptor *sys.SECURITY_DESCRIPTOR) error {
	info, err := os.Stat(path)
	if err == nil {
		if info.IsDir() {
			return nil
		}
		return &os.PathError{Op: "mkdir", Path: path, Err: syscall.ENOTDIR}
	}
	if !errors.Is(err, os.ErrNotExist) {
		return err
	}
	if parent := filepath.Dir(path); parent != path {
		if err := createPrivateDirectories(parent, descriptor); err != nil {
			return err
		}
	}
	name, err := sys.UTF16PtrFromString(path)
	if err != nil {
		return &os.PathError{Op: "mkdir", Path: path, Err: err}
	}
	attributes := sys.SecurityAttributes{Length: uint32(unsafe.Sizeof(sys.SecurityAttributes{})), SecurityDescriptor: descriptor}
	if err := sys.CreateDirectory(name, &attributes); err != nil && !errors.Is(err, sys.ERROR_ALREADY_EXISTS) {
		return &os.PathError{Op: "mkdir", Path: path, Err: err}
	}
	return nil
}

// openPrivate opens path with access and the disposition, and creates it with private access when the disposition creates a file.
// The share mode lets other open files read, write, rename and remove it, as the files of the other systems allow, so the owner of
// the process lock removes the file before it closes it. An existing file keeps its access list.
func openPrivate(path string, access, disposition, flags uint32) (*os.File, error) {
	descriptor, err := privateDescriptor(false)
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	name, err := sys.UTF16PtrFromString(path)
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	attributes := sys.SecurityAttributes{Length: uint32(unsafe.Sizeof(sys.SecurityAttributes{})), SecurityDescriptor: descriptor}
	share := uint32(sys.FILE_SHARE_READ | sys.FILE_SHARE_WRITE | sys.FILE_SHARE_DELETE)
	handle, err := sys.CreateFile(name, access, share, &attributes, disposition, sys.FILE_ATTRIBUTE_NORMAL|flags, 0)
	if errors.Is(err, sys.ERROR_FILE_EXISTS) {
		return nil, &os.PathError{Op: "open", Path: path, Err: os.ErrExist}
	}
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	return os.NewFile(uintptr(handle), path), nil
}

// appendAccess writes only at the end of the file, the access of O_APPEND that os.OpenFile asks for on Windows.
const appendAccess = sys.FILE_APPEND_DATA | sys.FILE_WRITE_ATTRIBUTES | sys.FILE_WRITE_EA | sys.READ_CONTROL | sys.SYNCHRONIZE

// CreateLogFile creates a new event-log file for appending with private access.
func (windows) CreateLogFile(path string) (*os.File, error) {
	return openPrivate(path, appendAccess, sys.CREATE_NEW, 0)
}

// AppendLogFile opens an event-log file for appending, creating it with private access when absent.
func (windows) AppendLogFile(path string) (*os.File, error) {
	return openPrivate(path, appendAccess, sys.OPEN_ALWAYS, 0)
}

// replacementAttempts is the number of unique names that CreateReplacementFile tries, the number that os.CreateTemp tries.
const replacementAttempts = 10000

// CreateReplacementFile creates a new file with a unique name beside path with private access, which os.Rename then moves over path
// with MOVEFILE_REPLACE_EXISTING; the moved file keeps its access list. os.CreateTemp gives the new file the access list that the
// folder passes to it and takes no security descriptor, so each name is created here with CREATE_NEW and the private descriptor, and
// a name that exists is replaced by another, as os.CreateTemp does. A failure names path.
func (windows) CreateReplacementFile(path string) (*os.File, error) {
	prefix := filepath.Join(filepath.Dir(path), "."+filepath.Base(path)+".")
	for range replacementAttempts {
		file, err := openPrivate(prefix+strconv.FormatUint(uint64(rand.Uint32()), 10), sys.GENERIC_READ|sys.GENERIC_WRITE,
			sys.CREATE_NEW, 0)
		if errors.Is(err, os.ErrExist) {
			continue
		}
		if err != nil {
			return nil, platform.FileError(path, err)
		}
		return file, nil
	}
	return nil, fmt.Errorf("%s: %w after %d unique names", path, os.ErrExist, replacementAttempts)
}

// fileRenameInfo is FILE_RENAME_INFO with the flags of FileRenameInfoEx and the first character of the new name; the name goes on
// past the end of the structure.
type fileRenameInfo struct {
	flags          uint32
	rootDirectory  sys.Handle
	fileNameLength uint32
	fileName       [1]uint16
}

// ReplaceFile moves the file at from over the file at to through SetFileInformationByHandle with FileRenameInfoEx and the flags
// REPLACE_IF_EXISTS and POSIX_SEMANTICS: the name to is given to the new file in one step also while another open of the earlier
// file that shares deletion holds it, and that open keeps reading the earlier file. os.Rename is MoveFileExW, which fails while such an
// open holds the file, so there is no fallback to it; a volume without POSIX semantics fails the replace.
func (windows) ReplaceFile(from, to string) error {
	fail := func(err error) error { return &os.LinkError{Op: "rename", Old: from, New: to, Err: err} }
	target, err := filepath.Abs(to)
	if err != nil {
		return fail(err)
	}
	name, err := sys.UTF16FromString(target)
	if err != nil {
		return fail(err)
	}
	source, err := sys.UTF16PtrFromString(from)
	if err != nil {
		return fail(err)
	}
	handle, err := sys.CreateFile(source, sys.DELETE|sys.SYNCHRONIZE, sys.FILE_SHARE_READ|sys.FILE_SHARE_WRITE|sys.FILE_SHARE_DELETE, nil,
		sys.OPEN_EXISTING, sys.FILE_FLAG_OPEN_REPARSE_POINT, 0)
	if err != nil {
		return fail(err)
	}
	// The buffer is of 8-byte words, so the handle in the structure is aligned; it holds the name with its terminating NUL.
	size := unsafe.Offsetof(fileRenameInfo{}.fileName) + uintptr(len(name))*2
	buffer := make([]uint64, (size+7)/8)
	information := (*fileRenameInfo)(unsafe.Pointer(&buffer[0]))
	information.flags = sys.FILE_RENAME_REPLACE_IF_EXISTS | sys.FILE_RENAME_POSIX_SEMANTICS
	information.fileNameLength = uint32(len(name)-1) * 2
	copy(unsafe.Slice(&information.fileName[0], len(name)), name)
	renameErr := sys.SetFileInformationByHandle(handle, sys.FileRenameInfoEx, (*byte)(unsafe.Pointer(information)), uint32(size))
	closeErr := sys.CloseHandle(handle)
	if renameErr != nil {
		return fail(renameErr)
	}
	if closeErr != nil {
		return fail(closeErr)
	}
	return nil
}

// OpenSharedFile opens the file at path for reading and shares reading, writing and deletion, so another process may replace or
// remove the file while it is open; os.Open shares no deletion, and a replace of the file then fails with a sharing violation.
func (windows) OpenSharedFile(path string) (*os.File, error) {
	name, err := sys.UTF16PtrFromString(path)
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	handle, err := sys.CreateFile(name, sys.GENERIC_READ, sys.FILE_SHARE_READ|sys.FILE_SHARE_WRITE|sys.FILE_SHARE_DELETE, nil,
		sys.OPEN_EXISTING, sys.FILE_ATTRIBUTE_NORMAL, 0)
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	return os.NewFile(uintptr(handle), path), nil
}

// OpenIndexFile opens or creates the index of an event file with private access; the open shares deletion, so the rotation of the
// event file renames the index while it is open.
func (windows) OpenIndexFile(path string) (*os.File, error) {
	return openPrivate(path, sys.GENERIC_READ|sys.GENERIC_WRITE, sys.OPEN_ALWAYS, 0)
}

// OpenProcessLockFile opens or creates the configuration ownership lock with private access.
func (windows) OpenProcessLockFile(path string) (*os.File, error) {
	return openPrivate(path, sys.GENERIC_READ|sys.GENERIC_WRITE, sys.OPEN_ALWAYS, 0)
}

// OpenAgentSetupLockFile opens or creates the user setup lock with private access and refuses a symbolic link: the open names the
// link itself (FILE_FLAG_OPEN_REPARSE_POINT), and an entry that is a reparse point fails as O_NOFOLLOW fails on the other systems.
func (windows) OpenAgentSetupLockFile(path string) (*os.File, error) {
	file, err := openPrivate(path, sys.GENERIC_READ|sys.GENERIC_WRITE, sys.OPEN_ALWAYS, sys.FILE_FLAG_OPEN_REPARSE_POINT)
	if err != nil {
		return nil, err
	}
	var information sys.ByHandleFileInformation
	if err := sys.GetFileInformationByHandle(sys.Handle(file.Fd()), &information); err != nil {
		return nil, errors.Join(&os.PathError{Op: "open", Path: path, Err: err}, file.Close())
	}
	if information.FileAttributes&sys.FILE_ATTRIBUTE_REPARSE_POINT != 0 {
		return nil, errors.Join(&os.PathError{Op: "open", Path: path, Err: syscall.ELOOP}, file.Close())
	}
	return file, nil
}

// ReadOnlyVolume reads the flags of the volume that holds the path; FILE_READ_ONLY_VOLUME is the flag of a volume that is mounted
// read-only.
func (w windows) ReadOnlyVolume(path string) (bool, error) {
	flags, err := w.volumeFlags(path)
	if err != nil {
		return false, err
	}
	return flags&sys.FILE_READ_ONLY_VOLUME != 0, nil
}

// systemVolumeFlags reads the flags of the file system of the volume that holds the path with GetVolumeInformationW.
func systemVolumeFlags(path string) (uint32, error) {
	name, err := sys.UTF16PtrFromString(path)
	if err != nil {
		return 0, &os.PathError{Op: "GetVolumePathName", Path: path, Err: err}
	}
	volume := make([]uint16, sys.MAX_LONG_PATH)
	if err := sys.GetVolumePathName(name, &volume[0], uint32(len(volume))); err != nil {
		return 0, &os.PathError{Op: "GetVolumePathName", Path: path, Err: err}
	}
	var flags uint32
	if err := sys.GetVolumeInformation(&volume[0], nil, 0, nil, nil, &flags, nil, 0); err != nil {
		return 0, &os.PathError{Op: "GetVolumeInformation", Path: path, Err: err}
	}
	return flags, nil
}

// defaultProgramExtensions are the program extensions when PATHEXT is not set: the extensions that the command processor runs by
// default.
const defaultProgramExtensions = ".COM;.EXE;.BAT;.CMD"

// programExtension reports whether the extension of path is one of extensions, a PATHEXT list, without regard to letter case. An
// empty list is the default list.
func programExtension(path, extensions string) bool {
	extension := filepath.Ext(path)
	if extension == "" || extension == "." {
		return false
	}
	if extensions == "" {
		extensions = defaultProgramExtensions
	}
	for _, listed := range strings.Split(extensions, ";") {
		if listed != "" && strings.EqualFold(listed, extension) {
			return true
		}
	}
	return false
}

// ExecutableFile reports whether the file is a regular file whose extension is a program extension of PATHEXT: Windows keeps no
// execute bit, and the command processor and the search of a program run a file by its extension.
// A PATHEXT that is no Unicode text is an error.
func (windows) ExecutableFile(path string, info os.FileInfo) (bool, error) {
	if !info.Mode().IsRegular() {
		return false, nil
	}
	extensions, err := programExtensions()
	if err != nil {
		return false, err
	}
	return programExtension(path, extensions), nil
}

// programExtensions is the one reading of PATHEXT of the Go sok and the Go host. It returns PATHEXT, read as the UTF-16 code units that the environment holds, or "" when it is not set or empty, which
// leaves the default list. A value with a code unit without its pair is no Unicode text and an error, because no list of extensions can
// be read from it and the default list would decide in its place; os.Getenv would replace such a code unit.
func programExtensions() (string, error) {
	if value, set := os.LookupEnv("PATHEXT"); !set || value == "" {
		return "", nil
	}
	name, err := sys.UTF16PtrFromString("PATHEXT")
	if err != nil {
		return "", err
	}
	size, err := sys.GetEnvironmentVariable(name, nil, 0)
	if size == 0 {
		return "", fmt.Errorf("PATHEXT: %w", err)
	}
	value := make([]uint16, size)
	read, err := sys.GetEnvironmentVariable(name, &value[0], size)
	if read == 0 || read >= size {
		return "", fmt.Errorf("PATHEXT changed during its read: %v", err)
	}
	return programExtensionsOf(value[:read])
}

// programExtensionsOf is the text of a PATHEXT of code units, or an error for a value with a code unit without its pair.
func programExtensionsOf(value []uint16) (string, error) {
	for at := 0; at < len(value); at++ {
		switch unit := value[at]; {
		case unit >= 0xD800 && unit < 0xDC00 && at+1 < len(value) && value[at+1] >= 0xDC00 && value[at+1] < 0xE000:
			at++
		case unit >= 0xD800 && unit < 0xE000:
			return "", fmt.Errorf("PATHEXT holds no Unicode text: %s", string(utf16.Decode(value)))
		}
	}
	return string(utf16.Decode(value)), nil
}

// ProgramName is the base name of the path without its extension when that extension is a program extension of PATHEXT, the
// name by which the command processor runs the program.
func (windows) ProgramName(path string) (string, error) {
	extensions, err := programExtensions()
	if err != nil {
		return "", err
	}
	base := filepath.Base(path)
	if programExtension(base, extensions) {
		return strings.TrimSuffix(base, filepath.Ext(base)), nil
	}
	return base, nil
}

// ProgramFile is the declared path with ".exe" appended, the name that go build and cargo give an executable for Windows. The
// file is named here, because os/exec tries each extension of PATHEXT for a path without one and so also starts a batch file of
// that name through cmd.exe, while the standard library of Rust tries only ".exe" (docs/spec/sidecars.md#executable-file).
func (windows) ProgramFile(declared string) string { return declared + ".exe" }

// drivePath reports whether path begins with a drive letter, ":" and a separator.
func drivePath(path string) bool {
	if len(path) < 3 || path[1] != ':' || (path[2] != '\\' && path[2] != '/') {
		return false
	}
	letter := path[0] | 0x20
	return letter >= 'a' && letter <= 'z'
}

// URLPath is "/" and the path on a drive letter with "/" for each separator, as RFC 8089 writes a file of Windows: C:\a b names
// /C:/a b (docs/spec/installation.md#file-urls). A path of a share and an extended path, which begin with two separators, have no
// file: URL.
func (windows) URLPath(path string) (string, error) {
	if !drivePath(path) {
		return "", fmt.Errorf("%s: a file: URL names only a path on a drive letter", path)
	}
	return "/" + strings.ReplaceAll(path, "\\", "/"), nil
}

// LocalPath is the path on a drive letter that the URL path names, with "\" for each "/": /C:/a b names C:\a b.
func (windows) LocalPath(urlPath string) (string, error) {
	rest, ok := strings.CutPrefix(urlPath, "/")
	if !ok || !drivePath(rest) || rest[2] != '/' {
		return "", fmt.Errorf("url names no path on a drive letter")
	}
	return strings.ReplaceAll(rest, "/", "\\"), nil
}

// ProgramFileNames is the name itself when it has a program extension of PATHEXT, and otherwise the name with each extension of
// PATHEXT in its order, which the command processor tries in each folder of PATH.
func (windows) ProgramFileNames(name string) ([]string, error) {
	extensions, err := programExtensions()
	if err != nil {
		return nil, err
	}
	if programExtension(name, extensions) {
		return []string{name}, nil
	}
	if extensions == "" {
		extensions = defaultProgramExtensions
	}
	var names []string
	for _, extension := range strings.Split(extensions, ";") {
		if extension != "" {
			names = append(names, name+strings.ToLower(extension))
		}
	}
	return names, nil
}

// ReplaceProcess starts the executable at path as a child process with the arguments, the environment and the standard handles of
// sok, waits for it and exits with its exit code, because Windows has no exec that replaces the program of a process
// (docs/spec/cli.md#operating-systems). The console delivers a Ctrl+C or a Ctrl+Break to every process attached to it, so the child
// receives it itself; sok takes both events while it waits and does not act on them, so it ends only after the child. It returns
// only when the child does not start.
func (windows) ReplaceProcess(path string, args, env []string) error {
	interrupts := make(chan os.Signal, 1)
	signal.Notify(interrupts, os.Interrupt)
	defer signal.Stop(interrupts)
	child := &exec.Cmd{Path: path, Args: args, Env: env, Stdin: os.Stdin, Stdout: os.Stdout, Stderr: os.Stderr}
	if err := child.Start(); err != nil {
		var start *os.PathError
		if errors.As(err, &start) {
			return start.Err
		}
		return err
	}
	if err := child.Wait(); err != nil {
		var exit *exec.ExitError
		if !errors.As(err, &exit) {
			return fmt.Errorf("wait: %w", err)
		}
	}
	os.Exit(child.ProcessState.ExitCode())
	return nil
}
