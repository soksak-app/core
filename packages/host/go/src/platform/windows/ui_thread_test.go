//go:build windows

package windows

import "testing"

// contract: host.main-thread.start-on-the-framework-thread
func TestTheStartOnTheMainThreadIsAccepted(t *testing.T) {
	if err := mainThreadError(7, 7); err != nil {
		t.Fatalf("a start on the main thread failed: %v", err)
	}
}

// contract: host.main-thread.start-on-the-framework-thread
func TestTheStartOnAnotherThreadNamesBothThreads(t *testing.T) {
	err := mainThreadError(9, 7)
	want := "the host starts on thread 9, not on the main thread 7 of the process, which the framework locks for its message loop"
	if err == nil || err.Error() != want {
		t.Fatalf("error %v, want %q", err, want)
	}
}
