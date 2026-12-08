package platform

import "errors"

// EndChildProcess ends the child process pid and waits for its exit. Windows has no zombie to reap: the process object ends with
// its last handle, so the end is KillProcess and the wait is WaitProcessExit, and a process that already ended needs neither.
func EndChildProcess(pid int) error {
	return errors.Join(KillProcess(pid), WaitProcessExit(pid))
}
