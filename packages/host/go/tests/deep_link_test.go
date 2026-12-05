package host_test

import (
	"fmt"
	"reflect"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// contract: deep-link.parse.accepts-core-and-plugin-owners
func TestDeepLinkParseAcceptsCoreAndPluginOwners(t *testing.T) {
	link, err := host.ParseDeepLink("soksak://core/tab.move?tab=a&x=1")
	if err != nil {
		t.Fatalf("core link was refused: %v", err)
	}
	if link.Owner != "core" || link.Command != "tab.move" || link.Name() != "core.tab.move" {
		t.Fatalf("core link parsed as owner %q command %q name %q", link.Owner, link.Command, link.Name())
	}
	if !reflect.DeepEqual(link.Params, map[string]string{"tab": "a", "x": "1"}) {
		t.Fatalf("core link params %v", link.Params)
	}
	plugin, err := host.ParseDeepLink("soksak://sample/open")
	if err != nil {
		t.Fatalf("plugin link was refused: %v", err)
	}
	if plugin.Name() != "sample.open" || len(plugin.Params) != 0 {
		t.Fatalf("plugin link parsed as name %q params %v", plugin.Name(), plugin.Params)
	}
}

// contract: deep-link.parse.decodes-percent-encoded-params
func TestDeepLinkParseDecodesPercentEncodedParams(t *testing.T) {
	link, err := host.ParseDeepLink("soksak://core/x?q=a+b%20c&%E2%82%A9=%EA%B0%80&path=%2Ftmp%2Fa.hwp")
	if err != nil {
		t.Fatalf("encoded link was refused: %v", err)
	}
	want := map[string]string{"q": "a b c", "₩": "가", "path": "/tmp/a.hwp"}
	if !reflect.DeepEqual(link.Params, want) {
		t.Fatalf("params %v, want %v", link.Params, want)
	}
}

// contract: deep-link.parse.rejects-other-scheme
func TestDeepLinkParseRejectsOtherScheme(t *testing.T) {
	_, err := host.ParseDeepLink("https://core/x")
	if err == nil || err.Error() != `scheme "https" is not soksak` {
		t.Fatalf("error %v", err)
	}
}

// contract: deep-link.parse.rejects-missing-owner-or-command
func TestDeepLinkParseRejectsMissingOwnerOrCommand(t *testing.T) {
	cases := map[string]string{
		"soksak:///x":       "owner is missing",
		"soksak://core":     "command is missing",
		"soksak://core/":    "command is missing",
		"soksak://core/a/b": "command has more than one segment",
	}
	for value, want := range cases {
		_, err := host.ParseDeepLink(value)
		if err == nil || err.Error() != want {
			t.Fatalf("%s: error %v, want %s", value, err, want)
		}
	}
}

// contract: deep-link.parse.rejects-bad-query
func TestDeepLinkParseRejectsBadQuery(t *testing.T) {
	cases := map[string]string{
		"soksak://core/x?a=%zz":   "invalid percent-encoding",
		"soksak://core/x?a=%":     "invalid percent-encoding",
		"soksak://core/x?a=1&a=2": "parameter a is repeated",
	}
	for value, want := range cases {
		_, err := host.ParseDeepLink(value)
		if err == nil || err.Error() != want {
			t.Fatalf("%s: error %v, want %s", value, err, want)
		}
	}
}

// contract: deep-link.parse.rejects-long-url
func TestDeepLinkParseRejectsLongURL(t *testing.T) {
	_, err := host.ParseDeepLink("soksak://core/x?a=" + strings.Repeat("a", 8192))
	if err == nil || err.Error() != "URL is longer than 8192 characters" {
		t.Fatalf("error %v", err)
	}
	_, err = host.ParseDeepLink("soksak://[::1/x")
	if err == nil || err.Error() != "URL does not parse" {
		t.Fatalf("unparsable URL error %v", err)
	}
}

// contract: deep-link.parse.rejects-empty-param-name
func TestDeepLinkParseRejectsEmptyParamName(t *testing.T) {
	_, err := host.ParseDeepLink("soksak://core/x?=x")
	if err == nil || err.Error() != "parameter name is empty" {
		t.Fatalf("error %v", err)
	}
}

// contract: deep-link.launch.kept-links-run-in-order-when-window-ready
func TestDeepLinkQueueRunsKeptLinksInOrderWhenWindowIsReady(t *testing.T) {
	var queue host.DeepLinkQueue
	received := make(chan string, 2)
	run := func(value string) { received <- value }
	queue.Keep("soksak://core/a", run)
	queue.Keep("soksak://core/b", run)
	if len(received) != 0 {
		t.Fatalf("kept links ran before the window was ready: %d", len(received))
	}
	queue.Ready(run)
	if got := []string{<-received, <-received}; !reflect.DeepEqual(got, []string{"soksak://core/a", "soksak://core/b"}) {
		t.Fatalf("ran %v, want the kept links in arrival order", got)
	}
}

// contract: deep-link.launch.later-link-runs-at-once
func TestDeepLinkQueueRunsLaterLinkAtOnce(t *testing.T) {
	var queue host.DeepLinkQueue
	received := make(chan string, 2)
	run := func(value string) { received <- value }
	queue.Ready(run)
	queue.Keep("soksak://core/c", run)
	if got := <-received; got != "soksak://core/c" {
		t.Fatalf("ran %q, want soksak://core/c", got)
	}
	queue.Ready(run)
	queue.Keep("soksak://core/d", run)
	if got := <-received; got != "soksak://core/d" {
		t.Fatalf("ran %q after a second ready notification, want soksak://core/d", got)
	}
}

// contract: deep-link.launch.links-run-in-arrival-order
// The function of the links holds the first link until every link was handed to the queue, so each handoff returns before a link
// runs, and the links that wait run one at a time in arrival order.
func TestDeepLinkQueueRunsLinksInArrivalOrderWithoutWaitingForThem(t *testing.T) {
	var queue host.DeepLinkQueue
	links := make([]string, 64)
	for index := range links {
		links[index] = fmt.Sprintf("soksak://core/open?index=%d", index)
	}
	release := make(chan struct{})
	received := make(chan string, len(links))
	run := func(value string) {
		<-release
		received <- value
	}
	queue.Ready(run)
	for _, link := range links {
		queue.Keep(link, run)
	}
	close(release)
	for index, want := range links {
		if got := <-received; got != want {
			t.Fatalf("link %d ran as %q, want %q", index, got, want)
		}
	}
}
