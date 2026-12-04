package host

import (
	"fmt"
	"runtime"
	"testing"
)

// contract: deep-link.launch.links-run-in-arrival-order
// The deep links that the framework delivers one after another reach the queue of the host in their order of arrival
// (docs/spec/native-host.md#deep-links). One processor runs the goroutines of the test, so a handoff that starts one goroutine per
// link runs the last link first: the scheduler runs the goroutine that was started last before the earlier ones.
func TestTheDeepLinksOfTheFrameworkReachTheQueueInTheirOrderOfArrival(t *testing.T) {
	defer runtime.GOMAXPROCS(runtime.GOMAXPROCS(1))
	session := &Session{host: &Host{}}
	links := make([]string, 64)
	for index := range links {
		links[index] = fmt.Sprintf("soksak://core/open?index=%d", index)
	}
	for _, link := range links {
		session.OpenDeepLink(link)
	}
	queue := &session.host.deepLinks
	queue.mu.Lock()
	held := len(queue.pending)
	queue.mu.Unlock()
	if held != len(links) {
		t.Fatalf("the queue holds %d links after the framework delivered %d", held, len(links))
	}
	received := make(chan string, len(links))
	queue.Ready(func(value string) { received <- value })
	for index, want := range links {
		if got := <-received; got != want {
			t.Fatalf("link %d of the queue is %q, want %q", index, got, want)
		}
	}
}
