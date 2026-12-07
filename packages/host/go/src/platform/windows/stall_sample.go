//go:build windows

package windows

// The heartbeat and the sample of a stall of the host on Windows (docs/spec/logging.md, stalls). The heartbeat is a message to the
// task window of the UI thread, which the message loop of the framework dispatches: the dispatch is the answer, on the monotonic
// clock of MonotonicNanos. Windows reports the start of the wait of a message loop to no other thread, so StallAwaitAwake returns
// at once and a heartbeat is also delivered to a UI thread that waits for a message. The sample takes snapshots of the process with
// PssCaptureSnapshot, which captures the context of every thread and a clone of the address space in one call, so the threads of
// the process run on while the stacks are read from the clone and no thread of the Go runtime stays suspended while Go code runs;
// dbghelp walks each stack (StackWalk64) and names its frames.

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"syscall"
	"time"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// wmStallHeartbeat is the message of the heartbeat to the task window of the UI thread.
const wmStallHeartbeat = 0x8000 + 2 // WM_APP + 2

// stallBeat is the state of the heartbeat: pending while a message waits for the UI thread, and the time of the last answer, or of
// the first heartbeat while none was answered.
var stallBeat struct {
	pending  atomic.Bool
	answered atomic.Uint64
}

// stallClock reads the monotonic clock of the heartbeat. The clock reads a function of the system that every supported Windows
// has, and the heartbeat has no error result, so a failure stops the process with its cause.
func stallClock() uint64 {
	now, err := implementation{}.MonotonicNanos()
	if err != nil {
		panic(fmt.Errorf("stall heartbeat: %w", err))
	}
	return now
}

// StallHeartbeat posts a heartbeat to the task window of the UI thread unless one waits there, and returns the time of the call
// and the time of the last answer. A heartbeat that cannot be posted, before the UI thread started or with a full message queue,
// is written to the standard error, and the answer stays late as for a UI thread that does not run.
func (implementation) StallHeartbeat() (uint64, uint64) {
	now := stallClock()
	stallBeat.answered.CompareAndSwap(0, now)
	if !stallBeat.pending.Swap(true) {
		if err := postStallHeartbeat(); err != nil {
			stallBeat.pending.Store(false)
			fmt.Fprintf(os.Stderr, "stall heartbeat: %v\n", err)
		}
	}
	return now, stallBeat.answered.Load()
}

// postStallHeartbeat posts the message of the heartbeat to the task window.
func postStallHeartbeat() error {
	uiThread.mu.Lock()
	window := uiThread.window
	uiThread.mu.Unlock()
	if window == 0 {
		return errors.New("the UI thread has no task window")
	}
	if posted, _, err := procPostMessageW.Call(window, wmStallHeartbeat, 0, 0); posted == 0 {
		return err
	}
	return nil
}

// answerStallHeartbeat is the answer of the UI thread to the message of the heartbeat.
func answerStallHeartbeat() {
	stallBeat.answered.Store(stallClock())
	stallBeat.pending.Store(false)
}

// StallAwaitAwake returns at once: Windows reports the start of the wait of a message loop to no other thread, so the watch
// cannot block through that wait.
func (implementation) StallAwaitAwake() {}

var (
	procGetPriorityClass = kernel32.NewProc("GetPriorityClass")
	procGetProcessTimes  = kernel32.NewProc("GetProcessTimes")
)

// basePriorities are the base priorities of the priority classes of a process (GetPriorityClass): 4 for the idle class, in which
// the system runs a process in the background, and 8 for the normal class.
var basePriorities = map[uint32]int32{
	0x40: 4, 0x4000: 6, 0x20: 8, 0x8000: 10, 0x80: 13, 0x100: 24,
}

// StallSchedule returns the base priority of the priority class of this process and the processor time, user and kernel, of its
// threads in nanoseconds.
func (implementation) StallSchedule() (int32, uint64, error) {
	class, _, err := procGetPriorityClass.Call(uintptr(sys.CurrentProcess()))
	if class == 0 {
		return 0, 0, fmt.Errorf("process schedule: GetPriorityClass: %w", err)
	}
	priority, ok := basePriorities[uint32(class)]
	if !ok {
		return 0, 0, fmt.Errorf("process schedule: unknown priority class %#x", class)
	}
	var creation, exit, kernel, user sys.Filetime
	if done, _, err := procGetProcessTimes.Call(uintptr(sys.CurrentProcess()), uintptr(unsafe.Pointer(&creation)),
		uintptr(unsafe.Pointer(&exit)), uintptr(unsafe.Pointer(&kernel)), uintptr(unsafe.Pointer(&user))); done == 0 {
		return 0, 0, fmt.Errorf("process schedule: GetProcessTimes: %w", err)
	}
	units := func(t sys.Filetime) uint64 { return uint64(t.HighDateTime)<<32 | uint64(t.LowDateTime) }
	return priority, (units(kernel) + units(user)) * 100, nil
}

const (
	// stallSnapshots is the number of snapshots of a sample and stallSnapshotEvery the time between their starts, so a sample
	// lasts one second.
	stallSnapshots     = 10
	stallSnapshotEvery = 100 * time.Millisecond
	// stallFrames is the most frames that a walk reads of one stack.
	stallFrames = 128

	pssCaptureVaClone       = 0x1
	pssCaptureThreads       = 0x80
	pssCaptureThreadContext = 0x100
	pssQueryVaCloneInfo     = 1
	pssWalkThreads          = 3
	// pssThreadFlagsTerminated is PSS_THREAD_FLAGS_TERMINATED: the thread ended before the snapshot.
	pssThreadFlagsTerminated = 1
	// contextFull is CONTEXT_FULL of amd64: the control, integer and floating point registers.
	contextFull         = 0x10000b
	imageFileMachineAMD = 0x8664
	addrModeFlat        = 3
	symOptionsUndname   = 0x2
	symOptionsDeferred  = 0x4
	errorNoMoreItems    = 259
	// amd64ContextSize is sizeof(CONTEXT) of amd64.
	amd64ContextSize = 1232
	// amd64Rsp, amd64Rbp and amd64Rip are the offsets of the registers in CONTEXT of amd64.
	amd64Rsp = 152
	amd64Rbp = 160
	amd64Rip = 248
)

var (
	procPssCaptureSnapshot   = kernel32.NewProc("PssCaptureSnapshot")
	procPssFreeSnapshot      = kernel32.NewProc("PssFreeSnapshot")
	procPssQuerySnapshot     = kernel32.NewProc("PssQuerySnapshot")
	procPssWalkMarkerCreate  = kernel32.NewProc("PssWalkMarkerCreate")
	procPssWalkMarkerFree    = kernel32.NewProc("PssWalkMarkerFree")
	procPssWalkSnapshot      = kernel32.NewProc("PssWalkSnapshot")
	procGetModuleHandleExW   = kernel32.NewProc("GetModuleHandleExW")
	procGetModuleFileNameW   = kernel32.NewProc("GetModuleFileNameW")
	dbghelp                  = sys.NewLazySystemDLL("dbghelp.dll")
	procSymSetOptions        = dbghelp.NewProc("SymSetOptions")
	procSymInitializeW       = dbghelp.NewProc("SymInitializeW")
	procSymCleanup           = dbghelp.NewProc("SymCleanup")
	procSymFromAddrW         = dbghelp.NewProc("SymFromAddrW")
	procStackWalk64          = dbghelp.NewProc("StackWalk64")
	procSymFunctionTableAcc  = dbghelp.NewProc("SymFunctionTableAccess64")
	procSymGetModuleBase64   = dbghelp.NewProc("SymGetModuleBase64")
	stallSampleMu            sync.Mutex
	errNoContextOfThread     = errors.New("the snapshot holds no context of the thread")
	errContextOfAnotherShape = errors.New("the context of the thread is not the context of amd64")
)

// pssThreadEntry is PSS_THREAD_ENTRY of processsnapshot.h.
type pssThreadEntry struct {
	exitStatus               uint32
	tebBaseAddress           uintptr
	processID, threadID      uint32
	affinityMask             uintptr
	priority, basePriority   int32
	lastSyscallFirstArgument uintptr
	lastSyscallNumber        uint16
	createTime, exitTime     [2]uint32
	kernelTime, userTime     [2]uint32
	win32StartAddress        uintptr
	captureTime              [2]uint32
	flags                    uint32
	suspendCount             uint16
	sizeOfContextRecord      uint16
	contextRecord            unsafe.Pointer
}

// address64 is ADDRESS64 of dbghelp.h.
type address64 struct {
	offset  uint64
	segment uint16
	mode    uint32
}

// stackFrame64 is STACKFRAME64 of dbghelp.h; kdHelp holds KDHELP64, which a walk in user mode does not read.
type stackFrame64 struct {
	addrPC, addrReturn, addrFrame, addrStack, addrBStore address64
	funcTableEntry                                       uintptr
	params                                               [4]uint64
	far, virtual                                         int32
	reserved                                             [3]uint64
	kdHelp                                               [14]uint64
}

// symbolInfo is SYMBOL_INFOW of dbghelp.h with room for a name of symbolNameLength characters.
type symbolInfo struct {
	sizeOfStruct, typeIndex uint32
	reserved                [2]uint64
	index, size             uint32
	modBase                 uint64
	flags                   uint32
	value, address          uint64
	register, scope, tag    uint32
	nameLen, maxNameLen     uint32
	name                    [symbolNameLength]uint16
}

const (
	symbolNameLength = 256
	// symbolInfoSize is sizeof(SYMBOL_INFOW), whose name holds one character.
	symbolInfoSize = 88
)

// threadSample is the stack of one thread in one snapshot, from the innermost frame out.
type threadSample struct {
	thread uint32
	frames []string
}

// SampleThreads takes stallSnapshots snapshots of the threads of this process, one each stallSnapshotEvery, and writes the stacks
// of each thread into path with the number of snapshots that found each stack.
func (implementation) SampleThreads(path string) error {
	if runtime.GOARCH != "amd64" {
		return fmt.Errorf("thread sampling reads the context of amd64, and this process runs on %s", runtime.GOARCH)
	}
	stallSampleMu.Lock()
	defer stallSampleMu.Unlock()
	names := map[uint64]string{}
	var snapshots [][]threadSample
	start := time.Now()
	for i := range stallSnapshots {
		if wait := time.Until(start.Add(time.Duration(i) * stallSnapshotEvery)); wait > 0 {
			// timer clock stall sample: the snapshots are taken at fixed instants of the clock, which no event of the system marks.
			time.Sleep(wait)
		}
		samples, err := snapshotThreads(names)
		if err != nil {
			return fmt.Errorf("thread sampling: %w", err)
		}
		snapshots = append(snapshots, samples)
	}
	if err := os.WriteFile(path, []byte(sampleText(os.Getpid(), snapshots)), 0o600); err != nil {
		return fmt.Errorf("thread sampling: %w", err)
	}
	return nil
}

// sampleText writes the snapshots: for each thread, each stack that it had, most frequent first, with the number of snapshots
// that found it.
func sampleText(pid int, snapshots [][]threadSample) string {
	type stack struct {
		frames []string
		count  int
	}
	threads := map[uint32]map[string]*stack{}
	counts := map[uint32]int{}
	for _, snapshot := range snapshots {
		for _, sample := range snapshot {
			stacks := threads[sample.thread]
			if stacks == nil {
				stacks = map[string]*stack{}
				threads[sample.thread] = stacks
			}
			key := strings.Join(sample.frames, "\n")
			if stacks[key] == nil {
				stacks[key] = &stack{frames: sample.frames}
			}
			stacks[key].count++
			counts[sample.thread]++
		}
	}
	ids := make([]uint32, 0, len(threads))
	for id := range threads {
		ids = append(ids, id)
	}
	sort.Slice(ids, func(i, j int) bool { return ids[i] < ids[j] })
	var text strings.Builder
	fmt.Fprintf(&text, "Sample of process %d: %d snapshots of every thread, one each %d ms.\n", pid, len(snapshots),
		stallSnapshotEvery.Milliseconds())
	for _, id := range ids {
		fmt.Fprintf(&text, "\nThread %d: in %d snapshots\n", id, counts[id])
		stacks := make([]*stack, 0, len(threads[id]))
		for _, s := range threads[id] {
			stacks = append(stacks, s)
		}
		sort.SliceStable(stacks, func(i, j int) bool {
			if stacks[i].count != stacks[j].count {
				return stacks[i].count > stacks[j].count
			}
			return strings.Join(stacks[i].frames, "\n") < strings.Join(stacks[j].frames, "\n")
		})
		for _, s := range stacks {
			fmt.Fprintf(&text, "  %d of %d:\n", s.count, counts[id])
			for _, frame := range s.frames {
				fmt.Fprintf(&text, "    %s\n", frame)
			}
		}
	}
	return text.String()
}

// snapshotThreads captures one snapshot and returns the stack of each of its threads, whose frames names names.
func snapshotThreads(names map[uint64]string) (samples []threadSample, err error) {
	var snapshot uintptr
	// default: a Pss function returns its error as its result and sets no error that GetLastError reads.
	if code, _, _ := procPssCaptureSnapshot.Call(uintptr(sys.CurrentProcess()),
		pssCaptureVaClone|pssCaptureThreads|pssCaptureThreadContext, contextFull, uintptr(unsafe.Pointer(&snapshot))); code != 0 {
		return nil, fmt.Errorf("PssCaptureSnapshot: %w", syscall.Errno(code))
	}
	defer func() {
		// default: a Pss function returns its error as its result and sets no error that GetLastError reads.
		if code, _, _ := procPssFreeSnapshot.Call(uintptr(sys.CurrentProcess()), snapshot); code != 0 {
			err = errors.Join(err, fmt.Errorf("PssFreeSnapshot: %w", syscall.Errno(code)))
		}
	}()
	var clone sys.Handle
	// default: a Pss function returns its error as its result and sets no error that GetLastError reads.
	if code, _, _ := procPssQuerySnapshot.Call(snapshot, pssQueryVaCloneInfo, uintptr(unsafe.Pointer(&clone)),
		unsafe.Sizeof(clone)); code != 0 {
		return nil, fmt.Errorf("PssQuerySnapshot: %w", syscall.Errno(code))
	}
	procSymSetOptions.Call(symOptionsUndname | symOptionsDeferred)
	if done, _, err := procSymInitializeW.Call(uintptr(clone), 0, 1); done == 0 {
		return nil, fmt.Errorf("SymInitializeW: %w", err)
	}
	defer func() {
		if done, _, cleanupErr := procSymCleanup.Call(uintptr(clone)); done == 0 {
			err = errors.Join(err, fmt.Errorf("SymCleanup: %w", cleanupErr))
		}
	}()
	var marker uintptr
	// default: a Pss function returns its error as its result and sets no error that GetLastError reads.
	if code, _, _ := procPssWalkMarkerCreate.Call(0, uintptr(unsafe.Pointer(&marker))); code != 0 {
		return nil, fmt.Errorf("PssWalkMarkerCreate: %w", syscall.Errno(code))
	}
	defer func() {
		// default: a Pss function returns its error as its result and sets no error that GetLastError reads.
		if code, _, _ := procPssWalkMarkerFree.Call(marker); code != 0 {
			err = errors.Join(err, fmt.Errorf("PssWalkMarkerFree: %w", syscall.Errno(code)))
		}
	}()
	for {
		var entry pssThreadEntry
		// default: a Pss function returns its error as its result and sets no error that GetLastError reads.
		code, _, _ := procPssWalkSnapshot.Call(snapshot, pssWalkThreads, marker, uintptr(unsafe.Pointer(&entry)),
			unsafe.Sizeof(entry))
		if code == errorNoMoreItems {
			return samples, nil
		}
		if code != 0 {
			return nil, fmt.Errorf("PssWalkSnapshot: %w", syscall.Errno(code))
		}
		// A thread that ended before the snapshot runs no code and has no context, so it has no stack.
		if entry.flags&pssThreadFlagsTerminated != 0 {
			continue
		}
		frames, err := walkThread(clone, &entry, names)
		if err != nil {
			return nil, fmt.Errorf("thread %d: %w", entry.threadID, err)
		}
		samples = append(samples, threadSample{thread: entry.threadID, frames: frames})
	}
}

// walkThread walks the stack of the thread of entry in the clone of the snapshot and names its frames.
func walkThread(clone sys.Handle, entry *pssThreadEntry, names map[uint64]string) ([]string, error) {
	if entry.contextRecord == nil {
		return nil, errNoContextOfThread
	}
	if entry.sizeOfContextRecord < amd64ContextSize {
		return nil, errContextOfAnotherShape
	}
	// StackWalk64 changes the context, which CONTEXT of amd64 requires at an address that is a multiple of 16.
	buffer := make([]byte, amd64ContextSize+16)
	offset := (16 - int(uintptr(unsafe.Pointer(&buffer[0]))%16)) % 16
	context := buffer[offset : offset+amd64ContextSize]
	copy(context, unsafe.Slice((*byte)(entry.contextRecord), amd64ContextSize))
	register := func(at int) uint64 { return *(*uint64)(unsafe.Pointer(&context[at])) }
	frame := stackFrame64{
		addrPC:    address64{offset: register(amd64Rip), mode: addrModeFlat},
		addrFrame: address64{offset: register(amd64Rbp), mode: addrModeFlat},
		addrStack: address64{offset: register(amd64Rsp), mode: addrModeFlat},
	}
	var frames []string
	for len(frames) < stallFrames {
		// default: a failed step of StackWalk64 is the end of the stack, which the loop answers.
		walked, _, _ := procStackWalk64.Call(imageFileMachineAMD, uintptr(clone), 0, uintptr(unsafe.Pointer(&frame)),
			uintptr(unsafe.Pointer(&context[0])), 0, procSymFunctionTableAcc.Addr(), procSymGetModuleBase64.Addr(), 0)
		// The walk ends at the outermost frame, which StackWalk64 reports as a failed step or a frame without an address.
		if walked == 0 || frame.addrPC.offset == 0 {
			break
		}
		pc := frame.addrPC.offset
		name, ok := names[pc]
		if !ok {
			name = frameName(clone, pc)
			names[pc] = name
		}
		frames = append(frames, name)
	}
	return frames, nil
}

// frameName names the code address pc as `<module>!<function>+0x<offset>`: the function of Go code from the tables of the Go
// runtime, which dbghelp cannot read, and other code from dbghelp, which reads the symbols of a module or its exports. An
// address of no function is `<module>+0x<offset>`, and an address of no module is the address.
func frameName(clone sys.Handle, pc uint64) string {
	module, base := moduleOf(pc)
	if function := runtime.FuncForPC(uintptr(pc)); function != nil {
		return fmt.Sprintf("%s!%s+%#x", module, function.Name(), uintptr(pc)-function.Entry())
	}
	symbol := symbolInfo{sizeOfStruct: symbolInfoSize, maxNameLen: symbolNameLength}
	var displacement uint64
	// default: an address without a symbol is named by its module, so the failure is the answer.
	if found, _, _ := procSymFromAddrW.Call(uintptr(clone), uintptr(pc), uintptr(unsafe.Pointer(&displacement)),
		uintptr(unsafe.Pointer(&symbol))); found != 0 {
		length := min(int(symbol.nameLen), symbolNameLength)
		return fmt.Sprintf("%s!%s+%#x", module, syscall.UTF16ToString(symbol.name[:length]), displacement)
	}
	if base == 0 {
		return fmt.Sprintf("%#x", pc)
	}
	return fmt.Sprintf("%s+%#x", module, pc-base)
}

// moduleOf returns the file name and the base of the module that holds pc, which this process and the clone of a snapshot load at
// the same address, or the address and 0 for an address of no module.
func moduleOf(pc uint64) (string, uint64) {
	const fromAddress, unchangedRefcount = 0x4, 0x2
	var module uintptr
	// default: an address of no module is named by itself, so the failure is the answer.
	if found, _, _ := procGetModuleHandleExW.Call(fromAddress|unchangedRefcount, uintptr(pc), uintptr(unsafe.Pointer(&module))); found == 0 {
		// An address of no module, such as code that a runtime generated, is named by itself.
		return fmt.Sprintf("%#x", pc), 0
	}
	path := make([]uint16, sys.MAX_LONG_PATH)
	// default: a module without a readable file name is named by its base, so the failure is the answer.
	length, _, _ := procGetModuleFileNameW.Call(module, uintptr(unsafe.Pointer(&path[0])), uintptr(len(path)))
	if length == 0 {
		// A module whose file name cannot be read is named by its base address.
		return fmt.Sprintf("%#x", module), uint64(module)
	}
	return filepath.Base(syscall.UTF16ToString(path[:length])), uint64(module)
}
