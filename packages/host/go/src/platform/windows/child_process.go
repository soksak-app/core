//go:build windows

package windows

// The process group of a child process that the host starts as a sidecar, as the setup or as a program run
// (docs/spec/sidecars.md#declaration-and-startup). The process group of Windows is a job object: the system puts each process that a
// process of the job starts into the job, and TerminateJobObject ends them all. The process of a group is in its job from its
// creation, and the job ends its processes when its last handle closes (JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE), so a host that ends
// at any moment leaves no process of a group behind. A process that leads a session (NewSession) has no job and is a group of
// itself.

import (
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"sync"
	"syscall"
	"unsafe"

	"golang.org/x/sys/windows"
)

// processGroups holds the job of each group by the process id of its leader.
var processGroups struct {
	mu   sync.Mutex
	jobs map[int]windows.Handle
}

var procGetConsoleProcessList = windows.NewLazySystemDLL("kernel32.dll").NewProc("GetConsoleProcessList")

// consoleProcesses returns the processes that share the console of the host, or none for a host without a console, for which
// GetConsoleProcessList answers 0.
func consoleProcesses() []uint32 {
	list := make([]uint32, 64)
	for {
		// default: the call answers 0 for a host without a console, and that answer is the empty list.
		count, _, _ := procGetConsoleProcessList.Call(uintptr(unsafe.Pointer(&list[0])), uintptr(len(list)))
		if int(count) <= len(list) {
			return list[:count]
		}
		list = make([]uint32, count)
	}
}

// procThreadAttributeJobList is PROC_THREAD_ATTRIBUTE_JOB_LIST of Windows 10, the jobs that a new process is in from its creation.
const procThreadAttributeJobList = 0x0002000D

// StartProcessGroup starts command as the leader of a new console process group in a new job object that ends its processes
// when it closes, without a console window of its own when the host has no console. The process is in its job from its creation
// (PROC_THREAD_ATTRIBUTE_JOB_LIST), so a host that ends at any moment leaves no process of the group behind; the standard
// library names no job at the start, so the platform creates the process with CreateProcessW and gives command the process.
// The standard streams of command are files or nil, which is the null device; the process inherits these three handles and no
// other (PROC_THREAD_ATTRIBUTE_HANDLE_LIST). Wait of command reaps the process.
func (implementation) StartProcessGroup(command *exec.Cmd) (err error) {
	if command.Process != nil {
		return errors.New("start process group: the command has started")
	}
	// The error of the lookup of exec.Command, such as a program that is not on the path, fails the start as it fails Start.
	if command.Err != nil {
		return fmt.Errorf("start process group: %w", command.Err)
	}
	fail := func(err error) error { return fmt.Errorf("start process group %s: %w", command.Path, err) }
	streams := [3]any{command.Stdin, command.Stdout, command.Stderr}
	inherited := make([]windows.Handle, 0, 3)
	defer func() {
		for _, handle := range inherited {
			if closeErr := windows.CloseHandle(handle); closeErr != nil {
				err = errors.Join(err, fail(fmt.Errorf("close an inherited handle: %w", closeErr)))
			}
		}
	}()
	self := windows.CurrentProcess()
	for i, stream := range streams {
		var source windows.Handle
		switch file := stream.(type) {
		case nil:
			null, openErr := os.OpenFile(os.DevNull, []int{os.O_RDONLY, os.O_WRONLY, os.O_WRONLY}[i], 0)
			if openErr != nil {
				return fail(openErr)
			}
			defer null.Close()
			source = windows.Handle(null.Fd())
		case *os.File:
			source = windows.Handle(file.Fd())
		default:
			return fail(fmt.Errorf("standard stream %d is a %T, not a file", i, stream))
		}
		// The process inherits a copy of the handle that may be inherited, so the handle of the host stays private.
		var copied windows.Handle
		if dupErr := windows.DuplicateHandle(self, source, self, &copied, 0, true, windows.DUPLICATE_SAME_ACCESS); dupErr != nil {
			return fail(fmt.Errorf("standard stream %d: %w", i, dupErr))
		}
		inherited = append(inherited, copied)
	}
	job, err := newGroupJob()
	if err != nil {
		return fail(err)
	}
	attributes, err := windows.NewProcThreadAttributeList(2)
	if err != nil {
		windows.CloseHandle(job)
		return fail(err)
	}
	defer attributes.Delete()
	err = attributes.Update(windows.PROC_THREAD_ATTRIBUTE_HANDLE_LIST, unsafe.Pointer(&inherited[0]), uintptr(len(inherited))*unsafe.Sizeof(inherited[0]))
	if err == nil {
		err = attributes.Update(procThreadAttributeJobList, unsafe.Pointer(&job), unsafe.Sizeof(job))
	}
	if err != nil {
		windows.CloseHandle(job)
		return fail(err)
	}
	startup := windows.StartupInfoEx{
		StartupInfo: windows.StartupInfo{
			Flags:     windows.STARTF_USESTDHANDLES,
			StdInput:  inherited[0],
			StdOutput: inherited[1],
			StdErr:    inherited[2],
		},
		ProcThreadAttributeList: attributes.List(),
	}
	startup.Cb = uint32(unsafe.Sizeof(startup))
	flags := uint32(windows.CREATE_NEW_PROCESS_GROUP | windows.CREATE_UNICODE_ENVIRONMENT | windows.EXTENDED_STARTUPINFO_PRESENT)
	if len(consoleProcesses()) == 0 {
		flags |= windows.CREATE_NO_WINDOW
	}
	// A relative path names a file of the working directory of the process, as the start of the standard library takes it.
	path := command.Path
	if !filepath.IsAbs(path) && command.Dir != "" {
		path = filepath.Join(command.Dir, path)
	}
	application, err := windows.UTF16PtrFromString(path)
	if err != nil {
		windows.CloseHandle(job)
		return fail(err)
	}
	line, err := windows.UTF16PtrFromString(windows.ComposeCommandLine(command.Args))
	if err != nil {
		windows.CloseHandle(job)
		return fail(err)
	}
	environment, err := environmentBlock(command.Environ())
	if err != nil {
		windows.CloseHandle(job)
		return fail(err)
	}
	var directory *uint16
	if command.Dir != "" {
		if directory, err = windows.UTF16PtrFromString(command.Dir); err != nil {
			windows.CloseHandle(job)
			return fail(err)
		}
	}
	var created windows.ProcessInformation
	if err := windows.CreateProcess(application, line, nil, nil, true, flags, &environment[0], directory, &startup.StartupInfo,
		&created); err != nil {
		windows.CloseHandle(job)
		return fail(err)
	}
	windows.CloseHandle(created.Thread)
	pid := int(created.ProcessId)
	// The handle of the creation keeps the process id from naming another process until the process of command holds its own.
	process, findErr := os.FindProcess(pid)
	closeErr := windows.CloseHandle(created.Process)
	if findErr != nil {
		windows.TerminateJobObject(job, 1)
		windows.CloseHandle(job)
		return fail(errors.Join(findErr, closeErr))
	}
	command.Process = process
	processGroups.mu.Lock()
	if processGroups.jobs == nil {
		processGroups.jobs = map[int]windows.Handle{}
	}
	processGroups.jobs[pid] = job
	processGroups.mu.Unlock()
	if closeErr != nil {
		return fail(fmt.Errorf("close the process handle of the creation: %w", closeErr))
	}
	return nil
}

// environmentBlock is the environment block of CreateProcessW: each entry and NUL, and a NUL at the end.
func environmentBlock(environment []string) ([]uint16, error) {
	block := []uint16{}
	for _, entry := range environment {
		text, err := windows.UTF16FromString(entry)
		if err != nil {
			return nil, fmt.Errorf("environment entry %q: %w", entry, err)
		}
		block = append(block, text...)
	}
	if len(block) == 0 {
		block = append(block, 0)
	}
	return append(block, 0), nil
}

// newGroupJob creates the job of a group, which ends its processes when its last handle closes.
func newGroupJob() (windows.Handle, error) {
	job, err := windows.CreateJobObject(nil, nil)
	if err != nil {
		return 0, fmt.Errorf("CreateJobObject: %w", err)
	}
	limits := windows.JOBOBJECT_EXTENDED_LIMIT_INFORMATION{}
	limits.BasicLimitInformation.LimitFlags = windows.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
	if _, err := windows.SetInformationJobObject(job, windows.JobObjectExtendedLimitInformation, uintptr(unsafe.Pointer(&limits)),
		uint32(unsafe.Sizeof(limits))); err != nil {
		return 0, errors.Join(fmt.Errorf("SetInformationJobObject: %w", err), windows.CloseHandle(job))
	}
	return job, nil
}

// groupJob returns the job of the group pid, or 0 for a process that leads no job.
func groupJob(pid int) windows.Handle {
	processGroups.mu.Lock()
	defer processGroups.mu.Unlock()
	return processGroups.jobs[pid]
}

// EndProcessGroup ends every process of the job of the group pid with the exit code 1 and closes the job, or ends the process pid
// when it leads no job. A process that does not exist has ended.
func (implementation) EndProcessGroup(pid int) error {
	return endProcessGroup(pid, 1)
}

// statusControlCExit is STATUS_CONTROL_C_EXIT, the exit code of a console process that ends at CTRL_BREAK_EVENT without a handler,
// which is the exit by the termination (docs/spec/sidecars.md#declaration-and-startup).
const statusControlCExit = 0xC000013A

// endProcessGroup ends every process of the job of the group pid with code and closes the job, or ends the process pid with code
// when it leads no job.
func endProcessGroup(pid int, code uint32) error {
	processGroups.mu.Lock()
	job, ok := processGroups.jobs[pid]
	delete(processGroups.jobs, pid)
	processGroups.mu.Unlock()
	if !ok {
		if err := endProcess(pid, code); err != nil {
			return fmt.Errorf("end process group %d: %w", pid, err)
		}
		return nil
	}
	err := windows.TerminateJobObject(job, code)
	if closeErr := windows.CloseHandle(job); closeErr != nil {
		err = errors.Join(err, fmt.Errorf("close the job: %w", closeErr))
	}
	if err != nil {
		return fmt.Errorf("end process group %d: %w", pid, err)
	}
	return nil
}

// endProcess ends the process pid; OpenProcess answers ERROR_INVALID_PARAMETER for a process that does not exist, which has ended.
func endProcess(pid int, code uint32) error {
	if pid <= 0 || pid > 0xFFFFFFFF {
		return errors.New("out of range")
	}
	process, err := windows.OpenProcess(windows.PROCESS_TERMINATE|windows.SYNCHRONIZE, false, uint32(pid))
	if errors.Is(err, windows.ERROR_INVALID_PARAMETER) {
		return nil
	}
	if err != nil {
		return err
	}
	err = windows.TerminateProcess(process, code)
	// An ended process answers ERROR_ACCESS_DENIED to TerminateProcess; its handle still waits for its object.
	if errors.Is(err, windows.ERROR_ACCESS_DENIED) {
		if event, waitErr := windows.WaitForSingleObject(process, 0); waitErr == nil && event == windows.WAIT_OBJECT_0 {
			err = nil
		}
	}
	if closeErr := windows.CloseHandle(process); closeErr != nil {
		err = errors.Join(err, closeErr)
	}
	return err
}

// groupProcesses returns the processes of the job, or the process pid alone when job is 0.
func groupProcesses(job windows.Handle, pid int) ([]uint32, error) {
	if job == 0 {
		return []uint32{uint32(pid)}, nil
	}
	// JOBOBJECT_BASIC_PROCESS_ID_LIST: two numbers of 32 bits, the assigned processes and those in the list, then the list.
	for size := 64; ; size *= 2 {
		buffer := make([]uintptr, 1+size)
		err := windows.QueryInformationJobObject(job, windows.JobObjectBasicProcessIdList, uintptr(unsafe.Pointer(&buffer[0])),
			uint32(len(buffer))*uint32(unsafe.Sizeof(buffer[0])), nil)
		if errors.Is(err, windows.ERROR_MORE_DATA) {
			continue
		}
		if err != nil {
			return nil, fmt.Errorf("QueryInformationJobObject: %w", err)
		}
		listed := uint32(buffer[0] >> 32)
		ids := make([]uint32, listed)
		for i := range ids {
			ids[i] = uint32(buffer[1+i])
		}
		return ids, nil
	}
}

// TerminateProcessGroup asks the processes of the group pid to end: it posts WM_CLOSE to each of their top-level windows, and sends
// CTRL_BREAK_EVENT to the console process group pid when the group shares the console of the host. A group to which neither
// is delivered cannot be asked, as a process without a handler of SIGTERM ends at it on Linux, so the termination ends it with
// STATUS_CONTROL_C_EXIT, the exit of a console process at CTRL_BREAK_EVENT without a handler. A group without a process has ended.
func (implementation) TerminateProcessGroup(pid int) error {
	if err := terminateProcessGroup(pid); err != nil {
		return fmt.Errorf("terminate process group %d: %w", pid, err)
	}
	return nil
}

func terminateProcessGroup(pid int) error {
	members, err := groupProcesses(groupJob(pid), pid)
	if err != nil {
		return err
	}
	asked, err := closeWindowsOf(members)
	if err != nil {
		return err
	}
	for _, member := range consoleProcesses() {
		if member == uint32(pid) {
			if err := windows.GenerateConsoleCtrlEvent(windows.CTRL_BREAK_EVENT, uint32(pid)); err != nil {
				return fmt.Errorf("GenerateConsoleCtrlEvent: %w", err)
			}
			asked = true
			break
		}
	}
	if asked {
		return nil
	}
	return endProcessGroup(pid, statusControlCExit)
}

// windowClose is the state of one enumeration of closeWindowsOf. The callback of EnumWindows is one callback of the process,
// because the system keeps each callback that syscall.NewCallback creates until the process ends, so the enumerations run one at
// a time on this state.
var windowClose struct {
	mu      sync.Mutex
	members map[uint32]bool
	posted  bool
	err     error
}

// closeWindowCallback posts WM_CLOSE to a top-level window of a process of windowClose.members.
var closeWindowCallback = syscall.NewCallback(func(window windows.HWND, _ uintptr) uintptr {
	const wmClose = 0x0010
	var owner uint32
	if _, err := windows.GetWindowThreadProcessId(window, &owner); err != nil || !windowClose.members[owner] {
		// default: a window that ended during the enumeration has no owner and is not a window of the group.
		return 1
	}
	if done, _, err := procPostMessageW.Call(uintptr(window), wmClose, 0, 0); done == 0 {
		windowClose.err = errors.Join(windowClose.err, fmt.Errorf("post WM_CLOSE to window %#x: %w", window, err))
		return 1
	}
	windowClose.posted = true
	return 1
})

// closeWindowsOf posts WM_CLOSE to each top-level window of the processes members and tells whether it posted one.
func closeWindowsOf(members []uint32) (bool, error) {
	if len(members) == 0 {
		return false, nil
	}
	windowClose.mu.Lock()
	defer windowClose.mu.Unlock()
	windowClose.members = make(map[uint32]bool, len(members))
	for _, member := range members {
		windowClose.members[member] = true
	}
	windowClose.posted, windowClose.err = false, nil
	if err := windows.EnumWindows(closeWindowCallback, nil); err != nil {
		return false, fmt.Errorf("EnumWindows: %w", err)
	}
	return windowClose.posted, windowClose.err
}

// ExitedByTermination tells whether state is the exit by the termination: Windows has no terminate signal, so the exit with
// STATUS_CONTROL_C_EXIT, which a process without a handler of CTRL_BREAK_EVENT and a group that the termination ends take, is
// that exit, and a process that the termination asked by WM_CLOSE exits with the code that it chooses.
func (implementation) ExitedByTermination(state *os.ProcessState) bool {
	return uint32(state.ExitCode()) == statusControlCExit
}

// WaitProcessExit waits for the handle of the child process pid, which the system signals when the process ends, without closing
// the handle of its owner, so its owner still reads its exit. A process that does not exist has exited; OpenProcess answers
// ERROR_INVALID_PARAMETER for it.
func (implementation) WaitProcessExit(pid int) (err error) {
	if pid <= 0 || pid > 0xFFFFFFFF {
		return fmt.Errorf("wait for the exit of process %d: out of range", pid)
	}
	process, err := windows.OpenProcess(windows.SYNCHRONIZE, false, uint32(pid))
	if errors.Is(err, windows.ERROR_INVALID_PARAMETER) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("wait for the exit of process %d: %w", pid, err)
	}
	defer func() {
		if closeErr := windows.CloseHandle(process); closeErr != nil {
			err = errors.Join(err, fmt.Errorf("wait for the exit of process %d: close: %w", pid, closeErr))
		}
	}()
	event, err := windows.WaitForSingleObject(process, windows.INFINITE)
	if err != nil {
		return fmt.Errorf("wait for the exit of process %d: %w", pid, err)
	}
	if event != windows.WAIT_OBJECT_0 {
		return fmt.Errorf("wait for the exit of process %d: the wait answered %#x", pid, event)
	}
	return nil
}

// outputPipeBuffer is the size in bytes of the buffer of an output pipe, the buffer of a pipe of the other systems.
const outputPipeBuffer = 64 << 10

// OutputPipe is a named pipe `\\.\pipe\soksak-output-<pid>-<random>` with one instance, which refuses the clients of other
// computers. The read end is the server, opened for overlapped I/O, which the runtime reads through its completion port, so a
// read deadline ends a read that waits; a read of an anonymous pipe that waits cannot be ended. The write end is the client,
// opened for ordinary I/O, which a child writes as its standard output or standard error.
func (implementation) OutputPipe() (*os.File, *os.File, error) {
	var random [8]byte
	if _, err := rand.Read(random[:]); err != nil {
		return nil, nil, fmt.Errorf("output pipe: %w", err)
	}
	path := fmt.Sprintf(`\\.\pipe\soksak-output-%d-%s`, os.Getpid(), hex.EncodeToString(random[:]))
	name, err := windows.UTF16PtrFromString(path)
	if err != nil {
		return nil, nil, fmt.Errorf("output pipe %s: %w", path, err)
	}
	server, err := windows.CreateNamedPipe(name, windows.PIPE_ACCESS_INBOUND|windows.FILE_FLAG_OVERLAPPED|windows.FILE_FLAG_FIRST_PIPE_INSTANCE,
		windows.PIPE_TYPE_BYTE|windows.PIPE_WAIT|windows.PIPE_REJECT_REMOTE_CLIENTS, 1, outputPipeBuffer, outputPipeBuffer, 0, nil)
	if err != nil {
		return nil, nil, fmt.Errorf("output pipe %s: CreateNamedPipe: %w", path, err)
	}
	// The pipe listens from its creation, so the open of the client connects it.
	client, err := windows.CreateFile(name, windows.GENERIC_WRITE, 0, nil, windows.OPEN_EXISTING, 0, 0)
	if err != nil {
		return nil, nil, errors.Join(fmt.Errorf("output pipe %s: CreateFile: %w", path, err), windows.CloseHandle(server))
	}
	return os.NewFile(uintptr(server), path), os.NewFile(uintptr(client), path), nil
}
