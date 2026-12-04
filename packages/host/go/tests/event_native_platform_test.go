// The pull of the native ring through the platform (docs/spec/logging.md#writers): the host writer starts with the pull of
// the platform, and an empty ring yields no record and no loss.
package host_test

import (
	"fmt"
	"os"
	"os/exec"
	"strings"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// emptyNativeRingChild marks the child process that pulls the native ring: the ring and its loss counts belong to the process,
// and an earlier test of the same process may leave records in them, so the check runs in a process that no earlier test used.
// The load of the native library may still store records before the first pull: the Linux library registers the hook of its web
// process extension when the dynamic loader loads it, and the default policy gates the event native.observe.registered of that
// registration, so the first pull reports the count of the gate as native.log.gated. The child therefore empties the ring and
// takes its loss first, as the Rust test of the case does, and judges the pull of the empty ring after it.
const emptyNativeRingChild = "SOKSAK_EMPTY_NATIVE_RING_CHILD"

// contract: log.native.platform-pulls-the-ring
func TestThePlatformPullsAnEmptyNativeRingAsZeroBytesAndNoLoss(t *testing.T) {
	if os.Getenv(emptyNativeRingChild) == "" {
		command := exec.Command(os.Args[0], "-test.run", "^TestThePlatformPullsAnEmptyNativeRingAsZeroBytesAndNoLoss$", "-test.count=1")
		command.Env = append(os.Environ(), emptyNativeRingChild+"=1")
		if output, err := command.CombinedOutput(); err != nil {
			t.Fatalf("the child that pulls the native ring ended with %v: %s", err, output)
		}
		return
	}
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	for {
		n, err := system.PullNativeEvents(make([]byte, 4096))
		if err != nil {
			t.Fatalf("the pull of what the load of the library stored: %v", err)
		}
		if n == 0 {
			break
		}
	}
	for channel := uint8(0); channel < 2; channel++ {
		if _, _, err := system.TakeNativeEventLoss(channel); err != nil {
			t.Fatalf("the loss of what the load of the library stored in the channel %d: %v", channel, err)
		}
	}
	n, err := system.PullNativeEvents(make([]byte, 4096))
	if err != nil || n != 0 {
		t.Fatalf("pull of an empty ring: %d bytes, %v", n, err)
	}
	for channel := uint8(0); channel < 2; channel++ {
		events, bytes, err := system.TakeNativeEventLoss(channel)
		if err != nil || events != 0 || bytes != 0 {
			t.Fatalf("loss of an empty ring in the channel %d: %d events, %d bytes, %v", channel, events, bytes, err)
		}
	}
	if _, err := system.PullNativeEvents(nil); err == nil {
		t.Fatal("a pull into an empty buffer was accepted")
	}
}

// contract: log.native.platform-takes-the-policy
func TestThePlatformTakesThePolicyOfTheNativeLibraryAndRefusesALevelOutsideTheEnumeration(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = system.SetNativeEventPolicy([5]int8{4, 4, 4, 4, 4}) })
	if err := system.SetNativeEventPolicy([5]int8{4, 3, 2, -1, 0}); err != nil {
		t.Fatalf("a policy of levels and -1 was refused: %v", err)
	}
	for _, bad := range [][5]int8{{4, 4, 4, 4, 5}, {-2, 4, 4, 4, 4}} {
		if err := system.SetNativeEventPolicy(bad); err == nil {
			t.Fatalf("the policy %v was accepted", bad)
		}
	}
}

// contract: log.native.platform-reads-the-clock-and-takes-the-boot
func TestThePlatformReadsAMonotonicClockAndTakesTheBootIdentifier(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	first, err := system.MonotonicNanos()
	if err != nil || first == 0 {
		t.Fatalf("the clock reads %d, %v", first, err)
	}
	time.Sleep(2 * time.Millisecond)
	second, err := system.MonotonicNanos()
	if err != nil || second <= first || second-first > uint64(10*time.Second) {
		t.Fatalf("the clock moved from %d to %d, %v", first, second, err)
	}
	if err := system.SetEventBoot("1791-4242"); err != nil {
		t.Fatalf("a boot identifier of digits and '-' was refused: %v", err)
	}
	for _, bad := range []string{"", "a,b", `a"b`, "a.b", "a b"} {
		if err := system.SetEventBoot(bad); err == nil {
			t.Fatalf("the boot identifier %q was accepted", bad)
		}
	}
}

// contract: log.native.host-writer-starts-with-the-platform-pull
func TestTheHostWriterStartsWithThePullOfThePlatform(t *testing.T) {
	log, err := host.StartHostEventLog(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	events := readEventLog(t, log.Path())
	if len(events) == 0 || events[0]["event"] != "log.open" {
		t.Fatalf("events %v", events)
	}
	// Only native events that an earlier test of this process left in the ring follow log.open.
	for _, event := range events[1:] {
		if event["layer"] != "native" {
			t.Fatalf("events %v", events)
		}
	}
}

// contract: log.native.shutdown-flushes-the-observers-before-the-writer
func TestTheShutdownFlushesTheNativeObserversBeforeTheWriterFlush(t *testing.T) {
	log, err := host.StartHostEventLog(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(log.Close)
	flushed := false
	err = host.FlushEventLog(log, func() error {
		flushed = true
		// The flush of the observers stores the tail of a counted source; the writer flush that follows writes it.
		log.Emit(host.LevelInfo, "host.test.observer_tail", map[string]any{"count": 3})
		return nil
	})
	if err != nil || !flushed {
		t.Fatalf("the shutdown flush returned %v, observers flushed %v", err, flushed)
	}
	found := false
	for _, event := range readEventLog(t, log.Path()) {
		found = found || event["event"] == "host.test.observer_tail"
	}
	if !found {
		t.Fatal("the event stored by the flush of the observers is not in the file after the shutdown flush")
	}
}

// contract: log.native.shutdown-reports-a-failed-observer-flush
func TestTheShutdownReportsAFailedObserverFlushAndStillFlushesTheWriter(t *testing.T) {
	log, err := host.StartHostEventLog(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(log.Close)
	log.Emit(host.LevelInfo, "host.test.before_failure", map[string]any{})
	err = host.FlushEventLog(log, func() error { return fmt.Errorf("refused by the platform") })
	if err == nil || !strings.Contains(err.Error(), "native observers") || !strings.Contains(err.Error(), "refused by the platform") {
		t.Fatalf("the failed flush of the observers returned %v", err)
	}
	found := false
	for _, event := range readEventLog(t, log.Path()) {
		found = found || event["event"] == "host.test.before_failure"
	}
	if !found {
		t.Fatal("the writer was not flushed after the observer flush failed")
	}
}

// contract: log.native.platform-flushes-the-observers
func TestThePlatformFlushesTheNativeObserversWithoutAnError(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if err := system.FlushNativeObservers(); err != nil {
		t.Fatal(err)
	}
}
