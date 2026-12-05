//go:build darwin

package platform

import (
	"unsafe"

	"github.com/ebitengine/purego"
)

// MainLoop is the run loop of the main thread of a test process. Run runs it on the main thread until Stop, and each Signal makes it call
// the perform function of StartMainLoop on the main thread. On macOS it is the main CFRunLoop with a source in the common modes, so the
// blocks that the native library dispatches to the main queue run in the same loop.
type MainLoop struct {
	loop, source       uintptr
	run                func()
	signal, wake, stop func(uintptr)
}

// StartMainLoop loads CoreFoundation and adds the source whose signal calls perform to the main run loop.
func StartMainLoop(perform func()) (*MainLoop, error) {
	library, err := purego.Dlopen("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		return nil, err
	}
	var (
		l            MainLoop
		getMain      func() uintptr
		createSource func(allocator uintptr, order int, context unsafe.Pointer) uintptr
		addSource    func(loop, source, mode uintptr)
	)
	purego.RegisterLibFunc(&getMain, library, "CFRunLoopGetMain")
	purego.RegisterLibFunc(&createSource, library, "CFRunLoopSourceCreate")
	purego.RegisterLibFunc(&addSource, library, "CFRunLoopAddSource")
	purego.RegisterLibFunc(&l.signal, library, "CFRunLoopSourceSignal")
	purego.RegisterLibFunc(&l.wake, library, "CFRunLoopWakeUp")
	purego.RegisterLibFunc(&l.stop, library, "CFRunLoopStop")
	purego.RegisterLibFunc(&l.run, library, "CFRunLoopRun")
	commonModes, err := purego.Dlsym(library, "kCFRunLoopCommonModes")
	if err != nil {
		return nil, err
	}
	l.loop = getMain()
	// CFRunLoopSourceContext of version 0: ten words, of which the tenth is the perform function.
	var context [10]uintptr
	context[9] = purego.NewCallback(func(uintptr) { perform() })
	l.source = createSource(0, 0, unsafe.Pointer(&context[0]))
	addSource(l.loop, l.source, **(**uintptr)(unsafe.Pointer(&commonModes)))
	return &l, nil
}

// Run runs the main run loop on the calling thread, which is the main thread, until Stop.
func (l *MainLoop) Run() { l.run() }

// Signal makes the main run loop call perform on the main thread. Any goroutine calls it.
func (l *MainLoop) Signal() {
	l.signal(l.source)
	l.wake(l.loop)
}

// Stop ends Run. A test calls it from a step of the loop, so it ends a loop that runs.
func (l *MainLoop) Stop() { l.stop(l.loop) }

// callerIsMainThread is pthread_main_np of the system library.
var callerIsMainThread func() int32

func init() {
	library, err := purego.Dlopen("/usr/lib/libSystem.B.dylib", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		panic(err)
	}
	purego.RegisterLibFunc(&callerIsMainThread, library, "pthread_main_np")
}

// IsMainThread tells whether the calling thread is the main thread of the process.
func IsMainThread() bool { return callerIsMainThread() != 0 }
