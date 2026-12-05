//go:build linux

package linux

import (
	"errors"

	"github.com/soksak-app/core/packages/host/mygo/src/platform"
)

// ErrNoWorker is the refusal of the mygo framework on Linux. mygo runs its GTK handlers as Go code on the main thread, as purego
// callbacks that GTK calls from its main loop, and has no worker that runs them on another thread. The process loads WebKitGTK, and
// the collector of JavaScriptCore ends the process when it scans the main thread while Go code runs there on a goroutine stack
// (docs/spec/hosts.md#main-thread-of-the-wails-host).
var ErrNoWorker = errors.New("the mygo framework does not run on Linux: mygo runs its GTK handlers as Go code on the main thread " +
	"and has no worker")

func init() { platform.RefuseStart(ErrNoWorker) }
