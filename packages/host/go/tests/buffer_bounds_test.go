// The bounds of the buffers of the host (docs/spec/logging.md#bounds): each buffer holds at most a stated number of messages
// and bytes, a message beyond the bound is refused with an error, and the loss is the event `host.buffer.dropped`.
package host_test

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"syscall"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// A relayed request has no time limit, so the relay keeps no expired requests; the requests that the end of their document
// ended are the ones it remembers for their late replies, at most 256 of them.
// contract: buffers.relay-ended.bounded-and-counted
func TestTheRelayRemembersAtMost256EndedRequestsAndCountsTheOnesItForgets(t *testing.T) {
	log := support.UseRoomyEventLog(t)
	relay := host.NewRelay[string]()
	for i := 0; i < 256+5; i++ {
		result := relay.Request("doc", func(uint64) error {
			relay.Abandon(func(target string) bool { return target == "doc" })
			return nil
		})
		if result.Error == nil || result.Error.Code != 1003 {
			t.Fatalf("a request whose document closed answered %+v, want 1003", result)
		}
	}
	drops := support.BufferDrops(t, log)
	if len(drops) != 5 {
		t.Fatalf("%d events host.buffer.dropped, want 5: %v", len(drops), drops)
	}
	for _, drop := range drops {
		if drop["buffer"] != "relay ended requests" || drop["count"] != float64(1) || drop["bytes"] != float64(0) || drop["reason"] != "the buffer holds 256 requests" {
			t.Fatalf("drop %v", drop)
		}
	}
	// The five oldest are forgotten, so a late reply to the first request has no matching request; the newest is still
	// remembered, and its late reply is an observation.
	if err := relay.Resolve(1, "doc", host.ExposureResult{}); err == nil || err.Error() != "exposure reply 1 has no matching request" {
		t.Fatalf("late reply to a forgotten request: %v", err)
	}
	if err := relay.Resolve(261, "doc", host.ExposureResult{}); err != nil {
		t.Fatalf("late reply to a remembered request: %v, want it accepted as an observation", err)
	}
}

// contract: log.writer.event-over-size-bound-is-cut
func TestAnEventOverTheSizeBoundIsStoredCutWithItsOriginalSize(t *testing.T) {
	log := support.UseRoomyEventLog(t)
	// The text reaches the writer whole, as the fields of a relayed event do; a producer that serializes a value stops at the
	// bound before it (bounds.producer.fields-are-cut-while-serialized).
	oversize, err := json.Marshal(map[string]any{"text": strings.Repeat("é", 3<<20)})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := log.EmitRelayed(host.RelayedEvent{TsMicros: time.Now().UnixMicro(), MonoNs: 1, Layer: "host", Level: host.LevelInfo, Event: "host.test.oversize", Fields: oversize}); err != nil {
		t.Fatal(err)
	}
	host.EmitHost(host.LevelInfo, "host.test.small", map[string]any{"text": "kept"})
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	events := readEventLog(t, log.Path())
	var big, small map[string]any
	for _, event := range events {
		switch event["event"] {
		case "host.test.oversize":
			big = event
		case "host.test.small":
			small = event
		}
	}
	if big == nil || small == nil {
		t.Fatalf("events %v", events)
	}
	original := float64(len(`{"text":"`) + 2*(3<<20) + len(`"}`))
	head := big["fields"].(map[string]any)["head"].(string)
	if big["truncated"] != original || len(head) > host.EventHeadBytes || len(head) < host.EventHeadBytes-3 || !strings.HasPrefix(head, `{"text":"é`) || len(big["fields"].(map[string]any)) != 1 {
		t.Fatalf("truncated %v (want %v), head of %d bytes %.20q", big["truncated"], original, len(head), head)
	}
	if _, has := small["truncated"]; has || small["fields"].(map[string]any)["text"] != "kept" {
		t.Fatalf("the event under the bound changed: %v", small)
	}
	if small["seq"].(float64) != big["seq"].(float64)+1 {
		t.Fatalf("seq %v then %v", big["seq"], small["seq"])
	}
}

// contract: sidecars.write.wait-is-recorded
func TestALineThatIsWrittenAtOnceStoresNoWriteWait(t *testing.T) {
	log := support.UseRoomyEventLog(t)
	directory := t.TempDir()
	support.Fixture(t, directory, "echo", "on any drop\n")
	sidecars, err := host.NewSidecars(support.Declare(directory, `{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1}`), directory)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(sidecars.Stop)
	// The clock of the sidecars does not move, so each line is written at once by the clock that the write waits read.
	still := time.Unix(1, 0)
	sidecars.Now = func() time.Time { return still }
	owner := support.NewSidecarRecorder(t, "/p")
	for i := 0; i < 10; i++ {
		if err := owner.Send(sidecars, support.EchoSidecar, "s1", json.RawMessage(`{}`)); err != nil {
			t.Fatal(err)
		}
	}
	sidecars.Stop()
	if waits := support.WriteWaits(t, log); len(waits) != 0 {
		t.Fatalf("lines written at once stored write waits: %v", waits)
	}
}

// blockedSidecar starts a sidecar that reads nothing until the returned function releases it, fills its write queue, and
// returns the sidecars with the registered surfaces s1 to s<surfaces>. The owner has the project root `root`. now is the clock
// of the sidecars, or nil for the clock of the host.
func blockedSidecar(t *testing.T, log *host.EventLog, root string, surfaces int, now func() time.Time) (*host.Sidecars, func()) {
	t.Helper()
	directory := t.TempDir()
	fifo := filepath.Join(directory, "go")
	if err := testplatform.MakeFifo(fifo); err != nil {
		t.Fatal(err)
	}
	// Keep both ends open so cleanup can send the release even before the fixture opens the FIFO or after it exits.
	gate, err := os.OpenFile(fifo, os.O_RDWR|syscall.O_NONBLOCK, 0)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := gate.Close(); err != nil {
			t.Errorf("close fixture release pipe: %v", err)
		}
	})
	received := filepath.Join(directory, "received")
	// The fixture appends a line to the ready FIFO after it ignores TERM, and the check reads that line before it sends: a stop
	// that came before the trap would end the fixture by TERM before the writer wrote the queued lines.
	ready := filepath.Join(directory, "ready")
	if err := testplatform.MakeFifo(ready); err != nil {
		t.Fatal(err)
	}
	support.Fixture(t, directory, "echo", "ignore-term\nappend "+ready+" ready\nwait "+fifo+"\ndrain "+received+"\n")
	sidecars, err := host.NewSidecars(support.Declare(directory, `{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1}`), directory)
	if err != nil {
		t.Fatal(err)
	}
	var once sync.Once
	release := func() {
		once.Do(func() {
			if _, err := gate.WriteString("go\n"); err != nil {
				t.Errorf("release the fixture: %v", err)
			}
			sidecars.Stop()
		})
	}
	t.Cleanup(func() {
		release()
		if t.Failed() {
			if err := log.Flush(); err != nil {
				t.Errorf("flush fixture log: %v", err)
				return
			}
			for _, event := range support.ReadEvents(t, log.Path()) {
				if name, ok := event["event"].(string); ok && strings.HasPrefix(name, "sidecar.record.") {
					t.Log(event["fields"])
				}
			}
		}
	})
	sidecars.Now = now
	owner := support.NewSidecarRecorder(t, root)
	for i := 1; i <= surfaces; i++ {
		if err := owner.Send(sidecars, support.EchoSidecar, fmt.Sprintf("s%d", i), json.RawMessage(`{}`)); err != nil {
			t.Fatal(err)
		}
	}
	// The first send started the fixture; the open of the ready FIFO waits for the fixture to open it, and the read for its line.
	line, err := os.ReadFile(ready)
	if err != nil || string(line) != "ready\n" {
		t.Fatalf("the fixture is not ready: %q, %v", line, err)
	}
	// A line larger than the pipe of the sidecar (64 KiB at most on macOS) keeps the writer inside its write, so it takes no more
	// lines from the queue; a surface line of a long root does the same. The fixture waits until the writer starts that line.
	blocker := json.RawMessage(`{"data":"` + strings.Repeat("b", 2<<20) + `"}`)
	if err := owner.Send(sidecars, support.EchoSidecar, "s1", blocker); err != nil {
		t.Fatal(err)
	}
	if err := sidecars.AwaitWriting(support.EchoSidecar, 64<<10); err != nil {
		t.Fatal(err)
	}
	big := json.RawMessage(`{"data":"` + strings.Repeat("x", 20*1024) + `"}`)
	full := false
	for i := 0; i < 4000 && !full; i++ {
		if err := owner.Send(sidecars, support.EchoSidecar, "s1", big); err != nil {
			if !strings.Contains(err.Error(), "is not keeping up") {
				t.Fatal(err)
			}
			full = true
		}
	}
	if !full {
		t.Fatal("the queue never filled")
	}
	return sidecars, release
}

func response(name string, padding int) json.RawMessage {
	return json.RawMessage(`{"image":{"consumed":{"name":"` + name + `","pad":"` + strings.Repeat("p", padding) + `"}}}`)
}

// contract: buffers.sidecar-replies.bounded-by-messages
func TestThePendingRepliesOfASidecarHoldAtMostOneThousandAndTwentyFourMessages(t *testing.T) {
	log := support.UseRoomyEventLog(t)
	sidecars, release := blockedSidecar(t, log, "/p", 1, nil)
	var refused []string
	for i := 0; i < 1024+10; i++ {
		if err := sidecars.SendResponse(support.EchoSidecar, "s1", "a", response("a", 0)); err != nil {
			refused = append(refused, err.Error())
		}
	}
	want := "sidecar " + support.EchoSidecar + ": the pending replies reached 1024 messages, so a reply of surface s1 is dropped"
	if len(refused) != 10 || refused[0] != want {
		t.Fatalf("%d replies refused, first %q; want 10 and %q", len(refused), first(refused), want)
	}
	drops := support.BufferDrops(t, log)
	if len(drops) != 10 {
		t.Fatalf("%d events host.buffer.dropped, want 10: %v", len(drops), drops)
	}
	for _, drop := range drops {
		if drop["buffer"] != "sidecar "+support.EchoSidecar+" pending replies" || drop["count"] != float64(1) || drop["reason"] != "the buffer holds 1024 messages" || drop["bytes"].(float64) <= 0 {
			t.Fatalf("drop %v", drop)
		}
	}
	release()
}

// contract: buffers.sidecar-replies.bounded-by-bytes
func TestThePendingRepliesOfASidecarHoldAtMostFourMebibytes(t *testing.T) {
	log := support.UseRoomyEventLog(t)
	sidecars, release := blockedSidecar(t, log, "/p", 1, nil)
	var refused []string
	for i := 0; i < 4; i++ {
		if err := sidecars.SendResponse(support.EchoSidecar, "s1", "a", response("a", 3<<19)); err != nil {
			refused = append(refused, err.Error())
		}
	}
	if len(refused) != 2 || !strings.HasSuffix(refused[0], "the pending replies reached 4194304 bytes, so a reply of surface s1 is dropped") {
		t.Fatalf("refused %q; want two refusals that name 4194304 bytes", refused)
	}
	drops := support.BufferDrops(t, log)
	if len(drops) != 2 || drops[0]["reason"] != "the buffer holds 4194304 bytes" || drops[0]["count"] != float64(1) || drops[0]["bytes"].(float64) < 3<<19 {
		t.Fatalf("drops %v", drops)
	}
	release()
}

// contract: buffers.sidecar-closes.bounded-and-forgotten
func TestAPendingCloseBeyondTheBoundIsDroppedAndTheSurfaceIsNotWaitedFor(t *testing.T) {
	log := support.UseRoomyEventLog(t)
	// A long project root makes each close message large, so the bound in bytes is reached with few surfaces.
	root := "/" + strings.Repeat("r", 200<<10)
	sidecars, release := blockedSidecar(t, log, root, 30, nil)
	for i := 1; i <= 30; i++ {
		sidecars.Close(fmt.Sprintf("s%d", i))
	}
	drops := support.BufferDrops(t, log)
	if len(drops) == 0 {
		t.Fatal("no close was dropped")
	}
	for _, drop := range drops {
		if drop["buffer"] != "sidecar "+support.EchoSidecar+" pending closes" || drop["count"] != float64(1) || drop["reason"] != "the buffer holds 4194304 bytes" {
			t.Fatalf("drop %v", drop)
		}
	}
	// A dropped close is not awaited: the surfaces that wait for a reply are those whose close message was buffered.
	if waiting := len(sidecars.Closing()); waiting != 30-len(drops) {
		t.Fatalf("%d surfaces wait for a reply and %d closes were dropped; want 30 in all", waiting, len(drops))
	}
	release()
}

// contract: sidecars.write.wait-is-recorded
func TestALineThatWaitsInTheWriteQueueOfASidecarIsRecorded(t *testing.T) {
	log := support.UseRoomyEventLog(t)
	// The clock of the sidecars moves only when the check moves it: the writer is inside the write of the blocker and the lines
	// behind it are queued, the clock moves by one second, and the release lets the writer go on.
	var mu sync.Mutex
	at := time.Unix(1, 0)
	now := func() time.Time {
		mu.Lock()
		defer mu.Unlock()
		return at
	}
	_, release := blockedSidecar(t, log, "/p", 1, now)
	mu.Lock()
	at = at.Add(time.Second)
	mu.Unlock()
	release()
	waits := support.WriteWaits(t, log)
	queued, blocked := 0, 0
	for _, wait := range waits {
		if wait["name"] != support.EchoSidecar || wait["bytes"].(float64) <= 0 {
			t.Fatalf("write wait %v does not name %s with the bytes of the line", wait, support.EchoSidecar)
		}
		if wait["queued_us"].(float64) >= 1e6 {
			queued++
		}
		if wait["write_us"].(float64) >= 1e6 {
			blocked++
		}
	}
	if queued == 0 || blocked != 1 {
		t.Fatalf("%d waits of a second in the queue and %d blocked writes, want some and 1: %v", queued, blocked, waits)
	}
}

func first(list []string) string {
	if len(list) == 0 {
		return ""
	}
	return list[0]
}
