// Package platform declares the operating system specific behavior of the command line and selects the implementation
// of the current operating system. Each platform/<os>/ package registers its implementation with Register in init, and
// the command imports the packages of all operating systems, so only the implementation of the current operating system
// is registered.
package platform

import (
	"errors"
	"io"
	"net"
	"os"
	"time"
)

// Platform is the operating system specific behavior.
type Platform interface {
	// ProcessRunning returns nil when the process pid is running.
	ProcessRunning(pid int) error
	// EndpointTransport is the transport of endpoint.json that this system connects to, and the name of its connections in a
	// refusal of another transport: unix and unix sockets on Unix, pipe and named pipes on Windows
	// (docs/spec/endpoint.md#transport).
	EndpointTransport() (transport, connections string)
	// DialEndpoint connects to the address of endpoint.json.
	DialEndpoint(address string) (net.Conn, error)
	// ServiceProcessExists checks whether pid is the live sidecar service process that published the endpoint whose modification
	// time is published: a process that started later received the pid after the publisher ended
	// (docs/spec/persistent-services.md#endpoint-publisher). The hosts read it before they reuse an endpoint, and the installer
	// before it changes the version of a sidecar (docs/spec/persistent-services.md#updates). It is an error when this cannot be
	// determined.
	ServiceProcessExists(pid int, published time.Time) (bool, error)
	// Key is the release key (`<os>-<arch>`) of this platform; an architecture without a key is an error.
	Key() (string, error)
	// UserPath is nil when this operating system has the user PATH registration, and otherwise the reason that it has none
	// (docs/spec/cli.md#user-path-registration).
	UserPath() error
	// HomeVariable is the variable of the environment that names the home of the person: HOME on macOS and Linux, USERPROFILE on
	// Windows (docs/spec/cli.md#operating-systems).
	HomeVariable() string
	// UserPathVariable is the user PATH variable of the system, which the user PATH registration edits in place of startup files and
	// links, or nil where the login shells read the registration from startup files (docs/spec/cli.md#user-path-registration).
	UserPathVariable() UserPathVariable
	// OwnsFolder reports whether the effective user of this process owns the folder at path, read without following a symbolic
	// link at path.
	OwnsFolder(path string) (bool, error)
	// UserConfigFolder is the user configuration folder of the person whose home is home and whose login shell has the variables,
	// which holds the setup record of the user PATH registration (docs/spec/cli.md#user-path-registration).
	UserConfigFolder(home string, variables map[string]string) (string, error)
	// ExtractBundle extracts the release file of an application into the folder (docs/spec/installation.md#application-forms).
	ExtractBundle(release, folder string) error
	// BundleVersion is the version that the application at the path declares.
	BundleVersion(bundle string) (string, error)
	// IsBundle reports whether the folder at the path is an application of this platform: a bundle on macOS, an application
	// folder on Linux. A path that does not exist is no application; another error of reading the path is an error.
	IsBundle(path string) (bool, error)
	// ProgramFileNames are the file names under which a folder of PATH holds the program name, in the order of the search: the
	// name on Unix; on Windows the name itself when it has a program extension of PATHEXT, and otherwise the name with each
	// extension of PATHEXT in order, as the command processor searches.
	// A PATHEXT that is no Unicode text is an error.
	ProgramFileNames(name string) ([]string, error)
	// ProgramFile is the file that the system starts for a declared executable path of a sidecar: the path itself on macOS and
	// Linux, and the path with ".exe" appended on Windows (docs/spec/sidecars.md#executable-file). The hosts start a sidecar and
	// sok debug replay starts a replay executable through it.
	ProgramFile(declared string) string
	// URLPath is the path of the file: URL of the absolute path, before its escapes: the path itself on macOS and Linux, and on
	// Windows "/" and the path on a drive letter with "/" for each separator, as RFC 8089 writes it
	// (docs/spec/installation.md#file-urls). On Windows a path that is not on a drive letter is an error.
	URLPath(path string) (string, error)
	// LocalPath is the path of the file that the path of a file: URL names, with its escapes read: the inverse of URLPath. On
	// Windows a URL path that does not begin with "/", a drive letter, ":" and "/" is an error.
	LocalPath(urlPath string) (string, error)
	// ProgramName is the name of the program file at path: its base name, on Windows without a program extension of PATHEXT, so
	// sok.exe is named sok there.
	// A PATHEXT that is no Unicode text is an error.
	ProgramName(path string) (string, error)
	// ExecutableFile reports whether the file at path, which info describes, is a regular file that the system runs as a program:
	// one with an execute bit on Unix, and one whose extension is a program extension of PATHEXT on Windows. A PATHEXT that is no
	// Unicode text is an error, because no list of extensions can be read from it.
	ExecutableFile(path string, info os.FileInfo) (bool, error)
	// ExecutableBundle is the application that holds the executable at the path, or "" when the executable runs outside an
	// application.
	ExecutableBundle(executable string) (string, error)
	// WaitProcessEnd waits until the operating system reports that the process pid ended. It takes no time limit.
	WaitProcessEnd(pid int) error
	// CopyBundle copies an application to a destination that does not exist, also across volumes, keeping its modes and, on
	// macOS, its signature.
	CopyBundle(source, destination string) error
	// OpenApplication starts a new instance of the application bundle with the arguments. It activates the new instance
	// only when activate is set.
	OpenApplication(bundle string, arguments []string, activate bool) error
	// MonotonicNanos is the system-wide monotonic clock in nanoseconds that the events carry as mono_ns
	// (docs/spec/logging.md#event). It is the clock of the native library, so events of different processes compare.
	MonotonicNanos() (uint64, error)
	// LockFile takes an exclusive advisory lock on the open file and waits until it holds it, so the processes that update one
	// index exclude each other (docs/spec/logging.md#index). Closing the file releases the lock.
	LockFile(file *os.File) error
	// TryLockFile takes an exclusive advisory lock (flock LOCK_EX|LOCK_NB) on the open file without waiting. It reports false when
	// another open file holds the lock, which is the ownership of the configuration directory (docs/spec/endpoint.md#discovery). A
	// failure is a FileError of the file.
	TryLockFile(file *os.File) (bool, error)
	// PrepareLogDirectory creates the missing event-log directories with private access and restricts the final directory to mode 0700.
	PrepareLogDirectory(path string) error
	// CreateLogFile creates a new event-log file for appending with private access (mode 0600 on Unix).
	CreateLogFile(path string) (*os.File, error)
	// AppendLogFile opens an event-log file for appending, creating it with private access when absent.
	AppendLogFile(path string) (*os.File, error)
	// CreateReplacementFile creates a new file with a unique name beside path with private access (mode 0600 on Unix): a
	// replacement of path writes it and renames it over path (docs/spec/cli.md#operating-systems). A failure names path.
	CreateReplacementFile(path string) (*os.File, error)
	// ReplaceFile moves the file at from over the file at to in one step, so a reader of to finds the earlier file or the new one and
	// an open of the earlier file keeps reading it (docs/spec/cli.md#operating-systems). A failure is an *os.LinkError.
	ReplaceFile(from, to string) error
	// OpenSharedFile opens the file at path for reading and leaves it free to be replaced or removed while it is open, as a reader of a
	// file that another process replaces needs (docs/spec/cli.md#operating-systems). A failure is an *os.PathError.
	OpenSharedFile(path string) (*os.File, error)
	// OpenIndexFile opens or creates the index of an event file for reading and writing with private access (mode 0600 on Unix), and
	// leaves it free to be renamed while it is open, as the rotation of the event file moves it (docs/spec/logging.md#index).
	OpenIndexFile(path string) (*os.File, error)
	// OpenProcessLockFile opens or creates the configuration ownership lock with private access (mode 0600 on Unix).
	OpenProcessLockFile(path string) (*os.File, error)
	// OpenAgentSetupLockFile opens or creates the user setup lock with mode 0600 and refuses symbolic links.
	OpenAgentSetupLockFile(path string) (*os.File, error)
	// ReadOnlyVolume reports whether the file system of the path is mounted read-only (docs/spec/cli.md#mcp-registration).
	ReadOnlyVolume(path string) (bool, error)
	// RegisteredSok checks that the sok that the MCP registration names belongs to an application of this platform: on macOS it is
	// in Contents/MacOS of a folder whose name ends in .app (docs/spec/cli.md#mcp-registration).
	RegisteredSok(path string) error
	// HookEntry is the members after the member type of the entry of the session restart hook that sok setup writes into the hook
	// file of the agent, where line is the shell line of the hook (docs/spec/agent-roles.md#session-restart-hook): the member command
	// with the line on macOS and Linux, and on Windows the members of the entry that names a shell of Windows.
	HookEntry(agent HookAgent, line string) []HookMember
	// ReplaceProcess replaces the running process with the executable at path, with the arguments and the environment
	// (docs/spec/cli.md#the-window-of-an-agent). It returns only when the replacement fails.
	ReplaceProcess(path string, args, env []string) error
}

// HookAgent is the agent whose hook file holds an entry of the session restart hook.
type HookAgent int

const (
	// HookClaude is Claude Code, whose hook file is settings.json of a Claude folder.
	HookClaude HookAgent = iota
	// HookCodex is Codex, whose hook file is hooks.json of the Codex folder.
	HookCodex
)

// HookMember is one member of a hook entry, a key with a string value.
type HookMember struct{ Key, Value string }

var current Platform

// ReplaceFile moves the file at from over the file at to through ReplaceFile of the current platform
// (docs/spec/cli.md#operating-systems). A failure is an *os.LinkError, as of os.Rename.
func ReplaceFile(from, to string) error {
	system, err := Current()
	if err != nil {
		return &os.LinkError{Op: "rename", Old: from, New: to, Err: err}
	}
	return system.ReplaceFile(from, to)
}

// ReadSharedFile reads the whole file at path through OpenSharedFile of the current platform, so a replacement of the file by another
// process does not fail while it is read (docs/spec/cli.md#operating-systems). A failure is an *os.PathError, as of os.ReadFile.
func ReadSharedFile(path string) ([]byte, error) {
	system, err := Current()
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	file, err := system.OpenSharedFile(path)
	if err != nil {
		return nil, err
	}
	data, readErr := io.ReadAll(file)
	if readErr != nil {
		readErr = &os.PathError{Op: "read", Path: path, Err: readErr}
	}
	return data, errors.Join(readErr, file.Close())
}

// Register registers the implementation of the current operating system.
func Register(platform Platform) { current = platform }

// Current is the registered implementation. It is an error when no implementation exists for this operating system.
func Current() (Platform, error) {
	if current == nil {
		return nil, errors.New("no platform implementation is registered for this operating system")
	}
	return current, nil
}

// UserPathVariable is the variable PATH of the user that the system keeps apart from a shell, the value Path of HKCUEnvironment
// on Windows (docs/spec/cli.md#user-path-registration).
type UserPathVariable interface {
	// Read returns the value as the system keeps it, without expanding its references, whether the value expands references
	// (REG_EXPAND_SZ), and whether the value exists.
	Read() (value string, expands bool, present bool, err error)
	// Write stores the value with its kind of expansion and announces the change to the programs of the session.
	Write(value string, expands bool) error
}
