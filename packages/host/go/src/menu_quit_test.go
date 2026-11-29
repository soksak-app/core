package host

import (
	"testing"
	"time"
)

// quitRecord is the framework of a test: its Quit reports that the quit reached the framework.
type quitRecord struct {
	Framework
	quitted chan struct{}
}

func (q quitRecord) Quit() { q.quitted <- struct{}{} }

// contract: menu.application.quit-is-a-host-item
// The Quit item of the application menu is an item that the host runs, not a role of the framework: running it stores the source
// menu of its quit before the quit reaches the framework, so the exit request names the source that the host measured.
func TestTheQuitItemOfTheApplicationMenuRecordsItsSourceMenu(t *testing.T) {
	saved := framework
	quitted := make(chan struct{}, 1)
	framework = quitRecord{quitted: quitted}
	t.Cleanup(func() { framework = saved })
	menus, err := ApplicationMenuFor("en")
	if err != nil {
		t.Fatalf("the menu was not built: %v", err)
	}
	var quit *MenuItem
	for i := range menus[0].Items {
		if menus[0].Items[i].Key == "cmd+q" {
			quit = &menus[0].Items[i]
		}
	}
	if quit == nil {
		t.Fatal("the application menu has no Quit item")
	}
	if quit.Role != "" || quit.Run == nil {
		t.Fatalf("the Quit item has the role %q and run %v, want a host item that runs", quit.Role, quit.Run != nil)
	}
	// The item reads the current event of the application, which only the main thread reads.
	runOnMainThread(quit.Run)
	select {
	case <-quitted:
	case <-time.After(5 * time.Second):
		t.Fatal("the quit of the Quit item did not reach the framework")
	}
	source := pendingQuit.Swap(nil)
	if source == nil || (*source)["source"] != "menu" {
		t.Fatalf("the Quit item stored the source %v, want menu", source)
	}
}

// A menu quit without an event type stores only the menu as its source: the event type is absent, not zero.
// contract: host.menu-quit.without-event-type-names-only-the-menu
func TestAMenuQuitWithoutAnEventTypeNamesOnlyTheMenu(t *testing.T) {
	t.Cleanup(func() { pendingQuit.Store(nil) })
	QuitFromMenu(func() int { return -1 }, func() {})
	source := pendingQuit.Swap(nil)
	if source == nil || (*source)["source"] != "menu" {
		t.Fatalf("the Quit item stored the source %v, want menu", source)
	}
	if _, has := (*source)["event_type"]; has {
		t.Fatalf("the Quit item without an event type stored event_type %v", (*source)["event_type"])
	}
}
