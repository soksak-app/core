package host

import (
	"testing"
	"time"
)

// quitSteps is the framework of a test whose Step runs its task on the main thread of the test, as the framework runs a step, and
// counts the steps, and whose Quit reports that the quit reached the framework.
type quitSteps struct {
	Framework
	steps   *int
	quitted chan struct{}
}

func (q quitSteps) Step(task func()) {
	*q.steps++
	runOnMainThread(task)
}

func (q quitSteps) Quit() { q.quitted <- struct{}{} }

// contract: menu.application.quit-is-a-host-item
// The Quit item of the application menu is an item that the host runs, not a role of the framework: running it stores the source
// menu of its quit before the quit reaches the framework, so the exit request names the source that the host measured. A framework
// runs the item of a menu on a goroutine of its own (the click of a Wails menu item), and the current event is read only on the main
// thread, so the item reads the event type of its quit in a step of the main thread.
func TestTheQuitItemOfTheApplicationMenuRecordsItsSourceMenu(t *testing.T) {
	saved := framework
	steps := 0
	quitted := make(chan struct{}, 1)
	framework = quitSteps{steps: &steps, quitted: quitted}
	t.Cleanup(func() { framework = saved; pendingQuit.Store(nil) })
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
	ran := make(chan struct{})
	go func() {
		quit.Run()
		close(ran)
	}()
	<-ran
	select {
	case <-quitted:
	case <-time.After(5 * time.Second):
		t.Fatal("the quit of the Quit item did not reach the framework")
	}
	if steps == 0 {
		t.Fatal("the Quit item read the current event on the goroutine of the menu, not in a step of the main thread")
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
