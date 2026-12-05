//go:build linux

package linux

import (
	"os"
	"os/exec"
	"strconv"
	"syscall"
	"testing"
	"time"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
	_ "github.com/soksak-app/core/packages/sok/go/src/platform/linux"
)

// contract: sidecars-transport.endpoint.zombie-service-does-not-exist
func TestAZombieServiceProcessDoesNotExist(t *testing.T) {
	// A spawn that was not waited for stays as a zombie. kill(pid, 0) passes a zombie (V5-106), so a zombie does not exist: the
	// decision to discard a stale endpoint and respawn must not be blocked by a zombie.
	sleep := exec.Command("sleep", "30")
	if err := sleep.Start(); err != nil {
		t.Fatalf("start sleep failed: %v", err)
	}
	if err := sleep.Process.Kill(); err != nil {
		t.Fatalf("kill sleep failed: %v", err)
	}
	current, err := platform.Current()
	if err != nil {
		t.Fatalf("platform failed: %v", err)
	}
	// The end of the process makes it a zombie: the parent did not wait, so it stays in the table after it dies.
	if err := current.WaitProcessEnd(sleep.Process.Pid); err != nil {
		t.Fatalf("the killed sleep did not end: %v", err)
	}
	exists, err := current.ServiceProcessExists(sleep.Process.Pid, time.Now())
	if err != nil {
		t.Fatalf("inspect the zombie: %v", err)
	}
	if exists {
		// The state of the table at the failure: field 3 of stat is the state, and field 9 the flags.
		stat, err := os.ReadFile("/proc/" + strconv.Itoa(sleep.Process.Pid) + "/stat")
		t.Fatalf("a process that ended must not exist after its end: stat %q (%v)", stat, err)
	}
	if err := sleep.Wait(); err == nil {
		t.Fatal("the killed sleep exited successfully")
	}
}

// A process of another user did not publish the endpoint, although it started before the publication, because the service runs as
// the user of the host.
// contract: sidecars-transport.endpoint.foreign-process-is-not-the-publisher
func TestAProcessOfAnotherUserIsNotThePublisher(t *testing.T) {
	current, err := platform.Current()
	if err != nil {
		t.Fatalf("platform failed: %v", err)
	}
	if os.Geteuid() != 0 {
		// 1 is the init process, which root runs.
		exists, err := current.ServiceProcessExists(1, time.Now())
		if err != nil {
			t.Fatalf("inspect process 1: %v", err)
		}
		if exists {
			t.Fatal("process 1 of another user is not the publisher of an endpoint")
		}
		return
	}
	// Root starts a process of the user nobody (65534).
	sleep := exec.Command("sleep", "30")
	sleep.SysProcAttr = &syscall.SysProcAttr{Credential: &syscall.Credential{Uid: 65534, Gid: 65534}}
	if err := sleep.Start(); err != nil {
		t.Fatalf("start sleep as nobody failed: %v", err)
	}
	exists, inspectErr := current.ServiceProcessExists(sleep.Process.Pid, time.Now().Add(time.Minute))
	stopSleep(t, sleep)
	if inspectErr != nil {
		t.Fatalf("inspect the process of nobody: %v", inspectErr)
	}
	if exists {
		t.Fatalf("process %d of another user is not the publisher of an endpoint", sleep.Process.Pid)
	}
}

// A process that started later than the publication received the pid after the publisher ended, and a process of the user that
// started before the publication is the publisher. The publication precedes the start by a second, more than the clock tick in
// which Linux records a start time.
// contract: sok.linux.later-process-is-not-the-publisher
func TestAProcessThatStartedAfterThePublicationIsNotThePublisher(t *testing.T) {
	current, err := platform.Current()
	if err != nil {
		t.Fatalf("platform failed: %v", err)
	}
	published := time.Now().Add(-time.Second)
	sleep := exec.Command("sleep", "30")
	if err := sleep.Start(); err != nil {
		t.Fatalf("start sleep failed: %v", err)
	}
	pid := sleep.Process.Pid
	later, laterErr := current.ServiceProcessExists(pid, published)
	earlier, earlierErr := current.ServiceProcessExists(pid, time.Now().Add(time.Minute))
	stopSleep(t, sleep)
	if laterErr != nil || earlierErr != nil {
		t.Fatalf("inspect process %d: %v, %v", pid, laterErr, earlierErr)
	}
	if later {
		t.Fatalf("process %d started after the publication, so it is not the publisher", pid)
	}
	if !earlier {
		t.Fatalf("process %d of the user started before the publication, so it is the publisher", pid)
	}
}

// A service publishes its endpoint at once after its start, and the modification time of the endpoint file is its publication.
// The kernel stamps a file with its coarse clock, which holds the time of its last update by the timer interrupt, so the stamp of a
// file written in the clock tick of the start can lie before the start that the process table records. Each of the publications that follow a
// start at once names its process.
// contract: sok.linux.endpoint-written-after-the-start-names-its-process
func TestAnEndpointWrittenAtOnceAfterTheStartNamesItsProcess(t *testing.T) {
	current, err := platform.Current()
	if err != nil {
		t.Fatalf("platform failed: %v", err)
	}
	endpoint := t.TempDir() + "/endpoint.json"
	for round := 0; round < 200; round++ {
		sleep := exec.Command("sleep", "30")
		if err := sleep.Start(); err != nil {
			t.Fatalf("start sleep failed: %v", err)
		}
		pid := sleep.Process.Pid
		if err := os.WriteFile(endpoint, []byte(strconv.Itoa(pid)), 0o600); err != nil {
			stopSleep(t, sleep)
			t.Fatal(err)
		}
		info, err := os.Stat(endpoint)
		if err != nil {
			stopSleep(t, sleep)
			t.Fatal(err)
		}
		exists, err := current.ServiceProcessExists(pid, info.ModTime())
		stopSleep(t, sleep)
		if err != nil {
			t.Fatalf("inspect process %d: %v", pid, err)
		}
		if !exists {
			t.Fatalf("round %d: process %d wrote its endpoint at %s after its start, so it is the publisher", round, pid, info.ModTime().Format(time.RFC3339Nano))
		}
	}
}

// A pid that no process has names no publisher.
// contract: sok.linux.pid-without-a-process-is-not-the-publisher
func TestAPIDWithoutAProcessIsNotThePublisher(t *testing.T) {
	current, err := platform.Current()
	if err != nil {
		t.Fatalf("platform failed: %v", err)
	}
	ended := exec.Command("true")
	if err := ended.Run(); err != nil {
		t.Fatalf("run true failed: %v", err)
	}
	for _, pid := range []int{ended.Process.Pid, 0} {
		exists, err := current.ServiceProcessExists(pid, time.Now())
		if err != nil {
			t.Fatalf("inspect pid %d: %v", pid, err)
		}
		if exists {
			t.Fatalf("pid %d names no process", pid)
		}
	}
}

// stopSleep kills the sleep that a test started and waits for its end.
func stopSleep(t *testing.T, sleep *exec.Cmd) {
	t.Helper()
	if err := sleep.Process.Kill(); err != nil {
		t.Fatalf("kill sleep failed: %v", err)
	}
	if err := sleep.Wait(); err == nil {
		t.Fatal("the killed sleep exited successfully")
	}
}
