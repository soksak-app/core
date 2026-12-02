//go:build darwin

package darwin

import (
	"bytes"
	"fmt"
	"os"
	"runtime"
	"testing"
	"time"

	"github.com/ebitengine/purego"
)

// callerIsMainThread is pthread_main_np of the system library: it tells whether the calling thread is the main thread of the process.
var callerIsMainThread func() int32

func init() {
	library, err := purego.Dlopen("/usr/lib/libSystem.B.dylib", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		panic(err)
	}
	purego.RegisterLibFunc(&callerIsMainThread, library, "pthread_main_np")
}

// offMainThread runs task on a goroutine locked to a thread other than the main thread, as the host calls the store from the
// goroutines of its endpoint.
func offMainThread(task func()) {
	done := make(chan bool)
	for {
		go func() {
			runtime.LockOSThread()
			if callerIsMainThread() != 0 {
				done <- false
				return
			}
			// A failure of task ends this goroutine through runtime.Goexit, which runs the deferred calls, so the test ends either way.
			defer func() { done <- true }()
			defer runtime.UnlockOSThread()
			task()
		}()
		if <-done {
			return
		}
	}
}

// A test writes one generic password under a service that no application uses, and removes it when the test ends.
// The service name is unique to the process and to the time of the test, so a run never reads or changes a stored secret.
// The store runs on the calling thread, a thread other than the main thread here, because a keychain call waits for the security
// daemon and the main thread would hold its callbacks for that wait.
// contract: settings.secret.keychain-item
func TestSecretItemIsWrittenReadOverwrittenAndRemoved(t *testing.T) {
	offMainThread(func() { secretItemIsWrittenReadOverwrittenAndRemoved(t) })
}

func secretItemIsWrittenReadOverwrittenAndRemoved(t *testing.T) {
	service := fmt.Sprintf("app.soksak.plugin-secret.test-%d-%d", os.Getpid(), time.Now().UnixNano())
	account := "test-plugin/token"
	t.Cleanup(func() {
		if err := (implementation{}).SecretDelete(service, account); err != nil {
			t.Errorf("the test item of account %s was not removed: %v", account, err)
		}
	})

	if _, found, err := (implementation{}).SecretGet(service, account); err != nil || found {
		t.Fatalf("SecretGet before the write answered found %v, %v; want no item", found, err)
	}

	first := []byte{0xff, 0x00, 'a'}
	if err := (implementation{}).SecretSet(service, account, first); err != nil {
		t.Fatalf("SecretSet: %v", err)
	}
	if value, found, err := (implementation{}).SecretGet(service, account); err != nil || !found || !bytes.Equal(value, first) {
		t.Fatalf("SecretGet answered %x, found %v, %v; want %x", value, found, err, first)
	}

	if err := (implementation{}).SecretSet(service, account, []byte("second")); err != nil {
		t.Fatalf("SecretSet overwrite: %v", err)
	}
	if value, found, err := (implementation{}).SecretGet(service, account); err != nil || !found || string(value) != "second" {
		t.Fatalf("SecretGet after the overwrite answered %q, found %v, %v; want \"second\"", value, found, err)
	}

	if err := (implementation{}).SecretDelete(service, account); err != nil {
		t.Fatalf("SecretDelete: %v", err)
	}
	if _, found, err := (implementation{}).SecretGet(service, account); err != nil || found {
		t.Fatalf("SecretGet after the delete answered found %v, %v; want no item", found, err)
	}
	if err := (implementation{}).SecretDelete(service, account); err != nil {
		t.Fatalf("SecretDelete of a missing item: %v", err)
	}
}
