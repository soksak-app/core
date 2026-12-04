//go:build windows

package windows

import (
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"

	sys "golang.org/x/sys/windows"
)

// stallWait is the longest wait for an answer of the UI thread.
const stallWait = 5 * time.Second

// awaitAnswer sends heartbeats until the UI thread answered one after after, and returns the last answer.
func awaitAnswer(t *testing.T, after uint64) uint64 {
	t.Helper()
	deadline := time.Now().Add(stallWait)
	for time.Now().Before(deadline) {
		if _, answered := (implementation{}).StallHeartbeat(); answered > after {
			return answered
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Fatalf("the UI thread answered no heartbeat within %v", stallWait)
	return 0
}

// contract: platform.windows.stall.heartbeat-is-a-message-of-the-ui-thread
func TestTheUIThreadAnswersTheHeartbeat(t *testing.T) {
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	now, answered := (implementation{}).StallHeartbeat()
	if answered == 0 || answered > now {
		t.Fatalf("the first heartbeat at %d answered %d", now, answered)
	}
	awaitAnswer(t, now)
}

// contract: platform.windows.stall.heartbeat-is-a-message-of-the-ui-thread
func TestABusyUIThreadLeavesTheHeartbeatLate(t *testing.T) {
	if err := startTestUIThread(); err != nil {
		t.Fatal(err)
	}
	started, _ := (implementation{}).StallHeartbeat()
	awaitAnswer(t, started)
	release := make(chan struct{})
	running := make(chan struct{})
	if err := post(func() { close(running); <-release }); err != nil {
		t.Fatal(err)
	}
	<-running
	(implementation{}).StallHeartbeat()
	time.Sleep(1200 * time.Millisecond)
	now, answered := (implementation{}).StallHeartbeat()
	close(release)
	if late := time.Duration(now - answered); late < time.Second {
		t.Fatalf("the heartbeat of a UI thread that ran one task for 1.2 s was %v late", late)
	}
	awaitAnswer(t, now)
}

// contract: platform.windows.stall.heartbeat-is-a-message-of-the-ui-thread
func TestTheAwaitOfTheWakeReturnsAtOnce(t *testing.T) {
	started := time.Now()
	(implementation{}).StallAwaitAwake()
	if waited := time.Since(started); waited > time.Second {
		t.Fatalf("the await of the wake returned after %v", waited)
	}
}

// contract: platform.windows.stall.schedule-reads-the-priority-class-and-the-processor-time
func TestTheScheduleReadsTheBasePriorityAndTheProcessorTime(t *testing.T) {
	priority, before, err := (implementation{}).StallSchedule()
	if err != nil {
		t.Fatal(err)
	}
	if priority != 8 {
		t.Fatalf("the base priority of a process of the normal class is %d, want 8", priority)
	}
	for spin := time.Now(); time.Since(spin) < 100*time.Millisecond; {
	}
	_, after, err := (implementation{}).StallSchedule()
	if err != nil {
		t.Fatal(err)
	}
	// A loaded machine gives the work less processor time than its 100 ms, but some.
	if after <= before {
		t.Fatalf("the processor time went from %d to %d ns over 100 ms of work", before, after)
	}
}

// contract: platform.windows.stall.sample-writes-the-stacks-of-the-threads
func TestTheSampleWritesTheStackOfAWaitingThread(t *testing.T) {
	event, err := sys.CreateEvent(nil, 1, 0, nil)
	if err != nil {
		t.Fatal(err)
	}
	defer sys.CloseHandle(event)
	thread := make(chan uint32, 1)
	waited := make(chan error, 1)
	go func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		thread <- sys.GetCurrentThreadId()
		_, err := sys.WaitForSingleObject(event, sys.INFINITE)
		waited <- err
	}()
	id := <-thread
	path := filepath.Join(t.TempDir(), "stall.txt")
	sampleErr := (implementation{}).SampleThreads(path)
	if err := sys.SetEvent(event); err != nil {
		t.Fatal(err)
	}
	if err := <-waited; err != nil {
		t.Fatal(err)
	}
	if sampleErr != nil {
		t.Fatal(sampleErr)
	}
	content, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	text := string(content)
	if !strings.HasPrefix(text, fmt.Sprintf("Sample of process %d: 10 snapshots of every thread, one each 100 ms.\n", os.Getpid())) {
		t.Fatalf("the sample starts with %q", strings.SplitN(text, "\n", 2)[0])
	}
	heading := fmt.Sprintf("\nThread %d: in 10 snapshots\n", id)
	at := strings.Index(text, heading)
	if at < 0 {
		t.Fatalf("the sample holds no thread %d in every snapshot:\n%s", id, text)
	}
	section := text[at+len(heading):]
	if end := strings.Index(section, "\nThread "); end >= 0 {
		section = section[:end]
	}
	// The stack holds the wait of the system, named by dbghelp, and the function of the test, named by the Go runtime.
	for _, frame := range []string{".dll!WaitForSingleObjectEx+", ".TestTheSampleWritesTheStackOfAWaitingThread.func1+"} {
		if !strings.Contains(section, frame) {
			t.Fatalf("the stack of thread %d holds no frame %q:\n%s", id, frame, section)
		}
	}
}
