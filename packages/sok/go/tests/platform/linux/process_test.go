//go:build linux

package linux

// Checks the process, clock, lock, owner and key operations of the Linux module of the platform interface of sok against the
// system that runs the test.

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"syscall"
	"testing"

	"golang.org/x/sys/unix"

	testplatform "github.com/soksak-app/core/packages/sok/go/tests/platform"
)

// The process table answers which processes run: the test process, a child that runs, and a process of another user run, and a
// child that ended and was reaped does not, with an error that names its pid.
// contract: sok.linux.process-running-answers-the-process-table
func TestProcessRunningAnswersTheProcessTable(t *testing.T) {
	current := selectedPlatform(t)
	if err := current.ProcessRunning(os.Getpid()); err != nil {
		t.Fatalf("the test process is running: %v", err)
	}
	sleep := exec.Command("sleep", "30")
	if os.Geteuid() == 0 {
		// Root starts the process of another user as the user nobody (65534); any other user has init, which root runs.
		sleep.SysProcAttr = &syscall.SysProcAttr{Credential: &syscall.Credential{Uid: 65534, Gid: 65534}}
	}
	if err := sleep.Start(); err != nil {
		t.Fatalf("start sleep: %v", err)
	}
	foreign := sleep.Process.Pid
	if os.Geteuid() != 0 {
		foreign = 1
	}
	runningErr, foreignErr := current.ProcessRunning(sleep.Process.Pid), current.ProcessRunning(foreign)
	stopSleep(t, sleep)
	if runningErr != nil {
		t.Fatalf("a running child is running: %v", runningErr)
	}
	if foreignErr != nil {
		t.Fatalf("process %d of another user is running: %v", foreign, foreignErr)
	}
	err := current.ProcessRunning(sleep.Process.Pid)
	if want := fmt.Sprintf("process %d is not running: no such process", sleep.Process.Pid); err == nil || err.Error() != want {
		t.Fatalf("a reaped child answered %v, want %s", err, want)
	}
}

// A pid that names no single process is not running: kill(2) sends to the process group of the caller for 0 and to every
// process that the caller may signal for -1, and the kernel reads a pid as a 32-bit number, so a larger number would name the
// process of its lower 32 bits.
// contract: sok.linux.pid-of-no-single-process-is-not-running
func TestAPIDOfNoSingleProcessIsNotRunning(t *testing.T) {
	for _, pid := range []int{0, -1, 1<<32 + 1} {
		err := selectedPlatform(t).ProcessRunning(pid)
		if want := fmt.Sprintf("process %d is not running: no process has this pid", pid); err == nil || err.Error() != want {
			t.Errorf("pid %d answered %v, want %s", pid, err, want)
		}
	}
}

// The monotonic clock of the events is CLOCK_MONOTONIC: a read lies between two reads of that clock by the test.
// contract: sok.linux.monotonic-clock-is-clock-monotonic
func TestTheMonotonicClockIsClockMonotonic(t *testing.T) {
	read := func() uint64 {
		var now unix.Timespec
		if err := unix.ClockGettime(unix.CLOCK_MONOTONIC, &now); err != nil {
			t.Fatal(err)
		}
		return uint64(now.Nano())
	}
	before := read()
	got, err := selectedPlatform(t).MonotonicNanos()
	after := read()
	if err != nil {
		t.Fatal(err)
	}
	if got < before || got > after {
		t.Fatalf("the monotonic clock read %d, want a value from %d to %d", got, before, after)
	}
}

// The lock of a file excludes the other open files of the same file until its file closes: a try of another open file answers
// false while the lock is held, and the lock of that file succeeds after the close.
// contract: sok.linux.lock-excludes-the-other-open-files
func TestTheLockExcludesTheOtherOpenFiles(t *testing.T) {
	current := selectedPlatform(t)
	path := filepath.Join(t.TempDir(), "index.lock")
	open := func() *os.File {
		file, err := current.OpenProcessLockFile(path)
		if err != nil {
			t.Fatal(err)
		}
		t.Cleanup(func() { _ = file.Close() })
		return file
	}
	holder, waiter, other := open(), open(), open()
	if err := current.LockFile(holder); err != nil {
		t.Fatal(err)
	}
	if locked, err := current.TryLockFile(waiter); locked || err != nil {
		t.Fatalf("a try while another open file holds the lock answered %v, %v; want false", locked, err)
	}
	if err := holder.Close(); err != nil {
		t.Fatal(err)
	}
	if err := current.LockFile(waiter); err != nil {
		t.Fatalf("the lock after the close of the holder: %v", err)
	}
	if locked, err := current.TryLockFile(other); locked || err != nil {
		t.Fatalf("a try while the second file holds the lock answered %v, %v; want false", locked, err)
	}
}

// The owner check reads the owner of the path itself: a folder of the test is owned, a folder of another user is not, and a
// symbolic link of the test to that folder is owned, because the check does not follow it; a missing path is an error that names
// it.
// contract: sok.linux.owner-check-reads-the-path-itself
func TestTheOwnerCheckReadsThePathItself(t *testing.T) {
	current := selectedPlatform(t)
	folder := t.TempDir()
	foreign, err := testplatform.ForeignOwnerDirectory(folder)
	if err != nil {
		t.Fatal(err)
	}
	link := filepath.Join(folder, "link")
	if err := os.Symlink(foreign, link); err != nil {
		t.Fatal(err)
	}
	for path, want := range map[string]bool{folder: true, foreign: false, link: true} {
		owned, err := current.OwnsFolder(path)
		if err != nil || owned != want {
			t.Fatalf("OwnsFolder(%s) = %v, %v; want %v", path, owned, err, want)
		}
	}
	missing := filepath.Join(folder, "missing")
	if _, err := current.OwnsFolder(missing); err == nil || err.Error() != "lstat "+missing+": no such file or directory" {
		t.Fatalf("OwnsFolder of a missing path = %v; want an error that names it", err)
	}
}

// The release key names the machine that uname(2) reports: x86_64 is linux-x64 and aarch64 is linux-arm64.
// contract: sok.linux.release-key-names-the-machine
func TestTheReleaseKeyNamesTheMachine(t *testing.T) {
	var name unix.Utsname
	if err := unix.Uname(&name); err != nil {
		t.Fatal(err)
	}
	machine := unix.ByteSliceToString(name.Machine[:])
	want, known := map[string]string{"x86_64": "linux-x64", "aarch64": "linux-arm64"}[machine]
	if !known {
		t.Fatalf("the machine %s has no release key", machine)
	}
	if key, err := selectedPlatform(t).Key(); err != nil || key != want {
		t.Fatalf("Key() = %q, %v; want %s", key, err, want)
	}
}

// The setup lock is created with mode 0600, a symbolic link at its path is refused, and a FIFO at its path opens without
// waiting for a writer.
// contract: sok.linux.setup-lock-refuses-a-link
func TestTheSetupLockRefusesALink(t *testing.T) {
	current := selectedPlatform(t)
	folder := t.TempDir()
	path := filepath.Join(folder, "setup.lock")
	file, err := current.OpenAgentSetupLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if got := permission(t, path); got != 0o600 {
		t.Fatalf("setup lock mode %o, want 600", got)
	}
	link := filepath.Join(folder, "link.lock")
	if err := os.Symlink(path, link); err != nil {
		t.Fatal(err)
	}
	if file, err := current.OpenAgentSetupLockFile(link); !errors.Is(err, unix.ELOOP) {
		if file != nil {
			_ = file.Close()
		}
		t.Fatalf("the open of a link answered %v, want ELOOP", err)
	}
	fifo := filepath.Join(folder, "fifo.lock")
	if err := unix.Mkfifo(fifo, 0o600); err != nil {
		t.Fatal(err)
	}
	file, err = current.OpenAgentSetupLockFile(fifo)
	if err != nil {
		t.Fatalf("the open of a FIFO: %v", err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}
