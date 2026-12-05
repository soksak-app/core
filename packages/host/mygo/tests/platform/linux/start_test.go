//go:build linux

package linux

import (
	"errors"
	"testing"
	"testing/fstest"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/mygo/src"
	mygolinux "github.com/soksak-app/core/packages/host/mygo/src/platform/linux"
)

// The run of the adapter on Linux returns the refusal of the Linux layer before the host starts: mygo runs its GTK handlers as Go
// code on the main thread and has no worker that runs them on another thread.
// contract: mygo.linux.start-is-refused-without-a-worker
func TestTheMygoHostOnLinuxRefusesToStartWithoutAWorker(t *testing.T) {
	err := adapter.Run(fstest.MapFS{}, host.Options{ConfigDir: t.TempDir()}, nil)
	if !errors.Is(err, mygolinux.ErrNoWorker) || err.Error() != mygolinux.ErrNoWorker.Error() {
		t.Fatalf("the run answered %v, want %v", err, mygolinux.ErrNoWorker)
	}
}
