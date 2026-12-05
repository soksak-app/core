//go:build diagnostics

package host

import "testing"

// The begin of a layout records whether the layout trace had noted the viewport of its ticket at that begin, and a ticket whose
// begin was not recorded is reported as such.
// contract: diagnostics.layout-begin.records-whether-the-viewport-was-noted
func TestTheBeginOfALayoutRecordsWhetherItsViewportWasNoted(t *testing.T) {
	const noted, missed, unseen = 9_000_001, 9_000_002, 9_000_003
	layoutViewports.mu.Lock()
	if layoutViewports.byTicket == nil {
		layoutViewports.byTicket = map[uint64]LayoutViewport{}
	}
	layoutViewports.byTicket[noted] = LayoutViewport{}
	layoutViewports.mu.Unlock()
	t.Cleanup(func() {
		layoutViewports.mu.Lock()
		delete(layoutViewports.byTicket, noted)
		layoutViewports.mu.Unlock()
	})
	recordLayoutBegin(noted)
	recordLayoutBegin(missed)
	if was, recorded := layoutBeginNoted(noted); !was || !recorded {
		t.Fatalf("the begin of a noted ticket is noted %t, recorded %t; want both", was, recorded)
	}
	if was, recorded := layoutBeginNoted(missed); was || !recorded {
		t.Fatalf("the begin of a ticket without a viewport is noted %t, recorded %t; want recorded only", was, recorded)
	}
	if _, recorded := layoutBeginNoted(unseen); recorded {
		t.Fatal("a ticket without a begin is recorded")
	}
}
