//go:build linux && cgo

package linux

/*
#include <stdbool.h>
#include <stdint.h>

typedef void (*wailsTask)(void *context);

extern void wailsRunOnWorker(const char *entry, wailsTask task, void *context);
extern void wailsRunOnMain(wailsTask call, void *context);
extern bool wailsIsWorkerThread(void);

// hostRunOnWorker of the native library takes a task and its context (main_thread_linux.h), and the worker entry of the Wails fork
// also takes the name of the entry, which it writes when a thread that is neither the main thread nor the worker calls it.
static void runOnWorker(wailsTask task, void *context) { wailsRunOnWorker("hostRunOnWorker", task, context); }

static uintptr_t worker(void) { return (uintptr_t)runOnWorker; }
static uintptr_t mainThread(void) { return (uintptr_t)wailsRunOnMain; }
static uintptr_t isWorker(void) { return (uintptr_t)wailsIsWorkerThread; }
*/
import "C"

import (
	// The mainthread package of the framework defines the functions above in mainthread_linux.c for the cgo GTK 3 backend, and the
	// application package links it, so they are linked into every program that imports this package.
	_ "github.com/wailsapp/wails/v3/pkg/application"

	hostlinux "github.com/soksak-app/core/packages/host/go/src/platform/linux"
)

// The functions are installed before any start of the library (docs/spec/hosts.md#main-thread-of-the-wails-host).
func init() {
	hostlinux.InstallMainThread(uintptr(C.worker()), uintptr(C.mainThread()), uintptr(C.isWorker()))
}
