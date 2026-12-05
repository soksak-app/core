//go:build diagnostics

package host_test

import (
	"fmt"
	"net"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The race of two starters of one process lock. The second start runs from the process lock hook, which exists only in diagnostic
// builds (docs/spec/logging.md#policy), so these tests build only with the tag diagnostics, as their Rust counterparts in
// tests/endpoint_test.rs run only with the feature diagnostics.

// contract: endpoint.lock.single-owner
func TestTwoStartersOfAStaleLockLeaveOneOwner(t *testing.T) {
	config := t.TempDir()
	stale := fmt.Sprintf(`{"pid":%d,"boot":"1700000000-4242"}`, endedProcess(t))
	ran, secondErr, firstErr := startBesideStaleLock(t, config, stale)
	if !ran {
		t.Fatal("the second start did not run at the stale lock")
	}
	if secondErr == nil || !strings.Contains(secondErr.Error(), "already owned by process") {
		t.Fatalf("the second start was not refused while the first start claims the lock: %v", secondErr)
	}
	if firstErr != nil {
		t.Fatalf("the first start failed: %v", firstErr)
	}
}

// contract: endpoint.lock.single-owner
func TestAStarterMeetsAnOwnerThatHasNotWrittenItsRecord(t *testing.T) {
	config := t.TempDir()
	ran, secondErr, firstErr := startBesideStaleLock(t, config, "")
	if !ran {
		t.Fatal("the second start did not run at the lock of the first start")
	}
	if secondErr == nil || !strings.Contains(secondErr.Error(), "already owned by a live process") {
		t.Fatalf("the second start was not refused while the owner has not written its record: %v", secondErr)
	}
	if firstErr != nil {
		t.Fatalf("the first start failed: %v", firstErr)
	}
}

// startBesideStaleLock starts an endpoint in config whose lock file has the content stale. A second start runs once, at the point where
// the first start has read the stale content and before it writes its record. It reports whether the second start ran, and the errors of
// the second and the first start.
func startBesideStaleLock(t *testing.T, config, stale string) (bool, error, error) {
	t.Helper()
	if err := os.WriteFile(filepath.Join(config, "process.lock"), []byte(stale), 0o600); err != nil {
		t.Fatal(err)
	}
	var fired atomic.Bool
	var ran bool
	var secondErr error
	var second *host.Endpoint
	host.SetProcessLockHook(func(directory string) {
		// The hook is process-wide, so it acts only on the directory of this test and on its first call.
		if directory != config || fired.Swap(true) {
			return
		}
		listener, err := net.Listen("tcp", "127.0.0.1:0")
		if err != nil {
			t.Fatal(err)
		}
		second = host.NewEndpoint(newTierBackend([]string{"main"}))
		info := host.EndpointInfo{Transport: "tcp", Address: listener.Addr().String(), PID: os.Getpid(),
			Application: "fixture", Version: "0.0.20", Started: time.Now()}
		secondErr = second.Serve(listener, info, config)
		ran = true
		if secondErr != nil {
			_ = listener.Close()
		}
	})
	defer host.SetProcessLockHook(nil)
	first := host.NewEndpoint(newTierBackend([]string{"main"}))
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	info := host.EndpointInfo{Transport: "tcp", Address: listener.Addr().String(), PID: os.Getpid(),
		Application: "fixture", Version: "0.0.20", Started: time.Now()}
	firstErr := first.Serve(listener, info, config)
	if firstErr == nil {
		t.Cleanup(func() { _ = first.Close() })
	}
	if second != nil {
		t.Cleanup(func() { _ = second.Close() })
	}
	return ran, secondErr, firstErr
}
