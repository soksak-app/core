//go:build windows

package windows

// The process group of a child process that the host starts as a sidecar (docs/spec/sidecars.md#declaration-and-startup). The
// process group of Windows is a job object: the system puts each process that a process of the job starts into the job, and
// TerminateJobObject ends them all. The standard library cannot name a job at the start of a process, so NewProcessGroup starts
// the process suspended and JoinProcessGroup assigns it to a new job before its first instruction runs, then resumes it. The job
// ends its processes when its last handle closes (JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE), so a host that ends leaves no process of
// a sidecar behind. A process that leads a session (NewSession) has no job and is a group of itself.

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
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

// ProgramFile is the declared path with ".exe" appended, the name that go build and cargo give an executable for Windows. The
// host names the file itself, because os/exec tries each extension of PATHEXT for a path without one and so also starts a
// batch file of that name through cmd.exe, while the Rust standard library tries only ".exe"
// (docs/spec/sidecars.md#executable-file).
func (implementation) ProgramFile(declared string) string { return declared + ".exe" }

// NewProcessGroup makes command start suspended as the leader of a new console process group, without a console window of its own
// when the host has no console, so JoinProcessGroup can assign it to its job before it runs.
func (implementation) NewProcessGroup(command *exec.Cmd) error {
	flags := uint32(windows.CREATE_SUSPENDED | windows.CREATE_NEW_PROCESS_GROUP)
	if len(consoleProcesses()) == 0 {
		flags |= windows.CREATE_NO_WINDOW
	}
	command.SysProcAttr = &syscall.SysProcAttr{CreationFlags: flags}
	return nil
}

// JoinProcessGroup assigns the suspended process of the started command to a new job object that ends its processes when it
// closes, and resumes the process. When the assignment fails, it ends the process, which ran no instruction, and returns the
// failure; the caller still reaps the process.
func (implementation) JoinProcessGroup(command *exec.Cmd) error {
	pid := command.Process.Pid
	process, err := windows.OpenProcess(windows.PROCESS_SET_QUOTA|windows.PROCESS_TERMINATE|windows.PROCESS_QUERY_LIMITED_INFORMATION,
		false, uint32(pid))
	if err != nil {
		return fmt.Errorf("join process group %d: open the process: %w", pid, err)
	}
	defer windows.CloseHandle(process)
	job, err := newGroupJob(process, uint32(pid))
	if err != nil {
		if endErr := windows.TerminateProcess(process, 1); endErr != nil {
			err = errors.Join(err, fmt.Errorf("end the suspended process: %w", endErr))
		}
		return fmt.Errorf("join process group %d: %w", pid, err)
	}
	processGroups.mu.Lock()
	if processGroups.jobs == nil {
		processGroups.jobs = map[int]windows.Handle{}
	}
	processGroups.jobs[pid] = job
	processGroups.mu.Unlock()
	return nil
}

// newGroupJob creates the job of the suspended process pid, assigns the process to it and resumes its thread.
func newGroupJob(process windows.Handle, pid uint32) (windows.Handle, error) {
	job, err := windows.CreateJobObject(nil, nil)
	if err != nil {
		return 0, fmt.Errorf("CreateJobObject: %w", err)
	}
	limits := windows.JOBOBJECT_EXTENDED_LIMIT_INFORMATION{}
	limits.BasicLimitInformation.LimitFlags = windows.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
	_, err = windows.SetInformationJobObject(job, windows.JobObjectExtendedLimitInformation, uintptr(unsafe.Pointer(&limits)),
		uint32(unsafe.Sizeof(limits)))
	if err == nil {
		err = windows.AssignProcessToJobObject(job, process)
	}
	if err == nil {
		err = resumeProcess(pid)
	}
	if err != nil {
		if closeErr := windows.CloseHandle(job); closeErr != nil {
			err = errors.Join(err, fmt.Errorf("close the job: %w", closeErr))
		}
		return 0, err
	}
	return job, nil
}

// resumeProcess resumes the threads of the suspended process pid: a process that starts suspended has one thread, its main
// thread, which the standard library does not return.
func resumeProcess(pid uint32) (err error) {
	snapshot, err := windows.CreateToolhelp32Snapshot(windows.TH32CS_SNAPTHREAD, 0)
	if err != nil {
		return fmt.Errorf("thread snapshot: %w", err)
	}
	defer func() {
		if closeErr := windows.CloseHandle(snapshot); closeErr != nil {
			err = errors.Join(err, fmt.Errorf("close the thread snapshot: %w", closeErr))
		}
	}()
	entry := windows.ThreadEntry32{Size: uint32(unsafe.Sizeof(windows.ThreadEntry32{}))}
	resumed := 0
	for err = windows.Thread32First(snapshot, &entry); err == nil; err = windows.Thread32Next(snapshot, &entry) {
		if entry.OwnerProcessID != pid {
			continue
		}
		thread, openErr := windows.OpenThread(windows.THREAD_SUSPEND_RESUME, false, entry.ThreadID)
		if openErr != nil {
			return fmt.Errorf("open thread %d: %w", entry.ThreadID, openErr)
		}
		_, resumeErr := windows.ResumeThread(thread)
		closeErr := windows.CloseHandle(thread)
		if resumeErr != nil {
			return fmt.Errorf("resume thread %d: %w", entry.ThreadID, resumeErr)
		}
		if closeErr != nil {
			return fmt.Errorf("close thread %d: %w", entry.ThreadID, closeErr)
		}
		resumed++
	}
	if !errors.Is(err, windows.ERROR_NO_MORE_FILES) {
		return fmt.Errorf("thread list: %w", err)
	}
	if resumed == 0 {
		return errors.New("the process has no thread to resume")
	}
	return nil
}

// groupJob returns the job of the group pid, or 0 for a process that leads no job.
func groupJob(pid int) windows.Handle {
	processGroups.mu.Lock()
	defer processGroups.mu.Unlock()
	return processGroups.jobs[pid]
}

// EndProcessGroup ends every process of the job of the group pid and closes the job, or ends the process pid when it leads no
// job. A process that does not exist has ended.
func (implementation) EndProcessGroup(pid int) error {
	processGroups.mu.Lock()
	job, ok := processGroups.jobs[pid]
	delete(processGroups.jobs, pid)
	processGroups.mu.Unlock()
	if !ok {
		if err := endProcess(pid); err != nil {
			return fmt.Errorf("end process group %d: %w", pid, err)
		}
		return nil
	}
	err := windows.TerminateJobObject(job, 1)
	if closeErr := windows.CloseHandle(job); closeErr != nil {
		err = errors.Join(err, fmt.Errorf("close the job: %w", closeErr))
	}
	if err != nil {
		return fmt.Errorf("end process group %d: %w", pid, err)
	}
	return nil
}

// endProcess ends the process pid; OpenProcess answers ERROR_INVALID_PARAMETER for a process that does not exist, which has ended.
func endProcess(pid int) error {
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
	err = windows.TerminateProcess(process, 1)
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
// is delivered cannot be asked, as a process without a handler of SIGTERM ends at it on Linux, so the termination ends it.
// A group without a process has ended.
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
	return implementation{}.EndProcessGroup(pid)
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

// ExitedByTermination is false: Windows has no terminate signal, and a process that the termination asked to end exits with the
// code that it chooses.
func (implementation) ExitedByTermination(*os.ProcessState) bool { return false }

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
