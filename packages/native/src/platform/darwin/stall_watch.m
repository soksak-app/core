#import <Foundation/Foundation.h>
#include <dlfcn.h>
#include <errno.h>
#include <libproc.h>
#include <mach/mach.h>
#include <mach/mach_time.h>
#include <pthread.h>
#include <ptrauth.h>
#include <string.h>
#include <time.h>
#include <limits.h>
#include <sys/resource.h>
#include <unistd.h>
#include <stdatomic.h>
#include "event_ring.h"
#import "observe_objc.h"
#import "json_write.h"
#include "stall_watch.h"

// The time of the last answer on the clock of sp_mono_ns, or of the first heartbeat while none exists.
static _Atomic uint64_t lastAnswer;
// True from the start of a wait of the main run loop until it wakes.
static atomic_bool runLoopWaits;
// The threads that wait for a wake of the run loop. Each one is signaled once.
static _Atomic uint32_t blockedThreads;
static dispatch_semaphore_t runLoopWoke;
// The counts of sp_stall_counts: the heartbeats that sent their block to the main thread, the sends whose wake reached a run loop
// that waited, and the blocks of heartbeats that ran.
static _Atomic uint64_t heartbeatsSent;
static _Atomic uint64_t heartbeatsSentInWait;
static _Atomic uint64_t heartbeatsAnswered;
// Set by sp_stall_set_send_in_next_wait_for_test until a send of sp_stall_await_awake reaches a wait of the run loop. Each call of
// the setter takes the next generation, so an injected send that missed its wait sets the injection again only for its own setting.
static atomic_bool sendInNextWait;
static _Atomic uint64_t sendInNextWaitSetting;
typedef void (*blocked_hook)(void);
// The hook of sp_stall_set_blocked_hook_for_test, or none.
static _Atomic(blocked_hook) blockedHook;
// The hook of sp_stall_set_send_hook_for_test, or none.
static _Atomic(blocked_hook) sendHook;

static void wakeBlockedThreads(void) {
    for (uint32_t count = atomic_exchange(&blockedThreads, 0); count > 0; count--) dispatch_semaphore_signal(runLoopWoke);
}

// Whether the current turn of the main run loop ran work of the recording of a check (sp_stall_mark_capture_work).
static atomic_bool captureWork;

void sp_stall_mark_capture_work(void) { atomic_store(&captureWork, true); }

// The time of the wake that started the current turn of the main run loop, or 0 before the first wake that the watch observed.
static _Atomic uint64_t turnEntry;

// Stores the turn that ends in a wait as `native.main.turn`, from its wake to its wait, while the class frame stores its trace events
// (docs/spec/logging.md#entrances), so the log tells the work that the system frameworks run on the main thread from the steps of a host.
// A turn runs at each display refresh of a drawing window, so the record is a trace event, which only a check that reads it stores.
// capture says that the turn ran work of the recording of a check, which a check that records an idle window tells from work.
static void storeTurn(uint64_t waited, bool capture) {
    uint64_t entry = atomic_exchange(&turnEntry, 0);
    if (entry == 0 || !sp_event_gate(SP_CLASS_FRAME, SP_EVENT_TRACE)) return;
    char fields[112];
    snprintf(fields, sizeof fields, "{\"entry_ns\":\"%llu\",\"return_ns\":\"%llu\",\"capture\":%s}", (unsigned long long)entry,
        (unsigned long long)waited, capture ? "true" : "false");
    sp_event(SP_CLASS_FRAME, SP_EVENT_TRACE, "native.main.turn", fields);
}

// The sampler of the main thread. No event of the system tells what a running thread executes, so while the class frame stores its
// trace events a thread of the watch reads the stack of the main thread once each millisecond of a turn that has run at least one
// millisecond, and stores each read as `native.main.sample` with the wake of its turn, so a check that finds a late turn reads the
// functions that ran in it. execinfo's backtrace reads only the calling thread, so the sampler suspends the main thread, reads its
// registers with thread_get_state and walks the frame records within the bounds of the main stack, and resumes it before it names
// the addresses with dladdr, which takes the lock of the loader that the suspended thread can hold. The thread blocks while the run
// loop waits and while the class frame stores no trace event, so an idle process and a release policy run no sample.
enum { kSampleFrames = 24 };
static const uint64_t kSampleIntervalNs = 1000000;
static dispatch_semaphore_t sampleWake;

// The main thread and the bounds of its stack, which the observer of the wakes notes on the main thread before it wakes the sampler.
static thread_act_t mainThread;
static uintptr_t mainStackLow, mainStackHigh;

static void noteMainThread(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        pthread_t thread = pthread_self();
        mainThread = pthread_mach_thread_np(thread);
        mainStackHigh = (uintptr_t)pthread_get_stackaddr_np(thread);
        mainStackLow = mainStackHigh - pthread_get_stacksize_np(thread);
    });
}

// Reads the program counter, the link register and the return addresses of the frame records of the main thread. The link
// register is the only record of the caller while the program counter is in a function that has no frame record of its own: a leaf
// without one, a prologue before it stores the record, or an epilogue after it restored the frame pointer. addLinkFrame decides
// after the thread resumed whether it names such a caller. No maintained library unwinds another thread of the process: libunwind
// and backtrace read only the calling thread.
static int readMainStack(uintptr_t *frames, int limit, uintptr_t *link) {
    thread_act_t main = mainThread;
    uintptr_t low = mainStackLow, high = mainStackHigh;
    if (thread_suspend(main) != KERN_SUCCESS) return -1;
    arm_thread_state64_t state;
    mach_msg_type_number_t count = ARM_THREAD_STATE64_COUNT;
    int depth = -1;
    if (thread_get_state(main, ARM_THREAD_STATE64, (thread_state_t)&state, &count) == KERN_SUCCESS) {
        depth = 0;
        frames[depth++] = (uintptr_t)ptrauth_strip((void *)arm_thread_state64_get_pc(state), ptrauth_key_return_address);
        *link = (uintptr_t)ptrauth_strip((void *)arm_thread_state64_get_lr(state), ptrauth_key_return_address);
        uintptr_t fp = arm_thread_state64_get_fp(state);
        // A frame record is two words, the caller's frame record and the return address, and each lies above the one it links from.
        while (depth < limit && fp >= low && fp + 2 * sizeof(uintptr_t) <= high && fp % sizeof(uintptr_t) == 0) {
            uintptr_t *record = (uintptr_t *)fp;
            uintptr_t back = (uintptr_t)ptrauth_strip((void *)record[1], ptrauth_key_return_address);
            if (back == 0) break;
            frames[depth++] = back;
            if (record[0] <= fp) break;
            fp = record[0];
        }
    }
    thread_resume(main);
    return depth;
}

// Inserts the link register as the second frame when it names a caller that the frame records leave out: it lies outside the
// function of the program counter, which a call inside that function leaves in it, and it is not the return address of the first
// frame record, which a function with its own record stored there. dladdr takes the lock of the loader, which the suspended main
// thread can hold, so this runs after the thread resumed.
static int addLinkFrame(uintptr_t *frames, int depth, int limit, uintptr_t link) {
    if (depth < 1 || link == 0) return depth; // silent: a failed read or a link register of zero names no caller, and the sample keeps its frames
    if (depth >= 2 && frames[1] == link) return depth; // silent: the first frame record already holds the caller
    Dl_info pc, caller;
    if (!dladdr((void *)frames[0], &pc) || !dladdr((void *)(link - 1), &caller)) return depth; // silent: an address outside every image names no function to compare, and the sample keeps its frames
    if (pc.dli_saddr != NULL && pc.dli_saddr == caller.dli_saddr) return depth; // silent: a link register inside the function of the program counter is the return of a call that function made
    int kept = depth < limit ? depth : limit - 1;
    memmove(frames + 2, frames + 1, (size_t)(kept - 1) * sizeof(uintptr_t));
    frames[1] = link;
    return kept + 1;
}

// Names each frame as `<image> <symbol>+<offset>`, or its address when no image names it. dladdr takes the lock of the loader, so
// this runs after the main thread resumed.
static NSMutableArray<NSString *> *frameNames(const uintptr_t *frames, int depth) {
    NSMutableArray<NSString *> *names = [NSMutableArray arrayWithCapacity:(NSUInteger)depth];
    for (int index = 0; index < depth; index++) {
        Dl_info info;
        if (dladdr((void *)frames[index], &info) && info.dli_sname) {
            const char *image = info.dli_fname ? strrchr(info.dli_fname, '/') : NULL;
            [names addObject:[NSString stringWithFormat:@"%s %s+%lu", image ? image + 1 : "?", info.dli_sname,
                (unsigned long)(frames[index] - (uintptr_t)info.dli_saddr)]];
        } else {
            [names addObject:[NSString stringWithFormat:@"0x%lx", (unsigned long)frames[index]]];
        }
    }
    return names;
}

static void storeSample(uint64_t entry, uint64_t at, const uintptr_t *frames, int depth) {
    @autoreleasepool {
        NSMutableArray<NSString *> *names = frameNames(frames, depth);
        NSDictionary *fields = @{@"entry_ns": [NSString stringWithFormat:@"%llu", (unsigned long long)entry],
            @"at_ns": [NSString stringWithFormat:@"%llu", (unsigned long long)at], @"frames": names};
        NSData *json = sp_json_data(fields, 0, NULL);
        if (!json) {
            sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.observe.failed",
                "{\"source\":\"stall_watch.samples\",\"kind\":\"sample\",\"reason\":\"the sample cannot be serialized\"}");
            return;
        }
        NSString *text = [[[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding] autorelease];
        sp_event(SP_CLASS_FRAME, SP_EVENT_TRACE, "native.main.sample", text.UTF8String);
    }
}

static void *sampleMainThread(void *unused) {
    (void)unused;
    pthread_setname_np("soksak.stall_watch.samples");
    uintptr_t frames[kSampleFrames];
    for (;;) {
        dispatch_semaphore_wait(sampleWake, DISPATCH_TIME_FOREVER);
        for (;;) {
            struct timespec pause = {0, (long)kSampleIntervalNs};
            nanosleep(&pause, NULL);
            if (atomic_load(&runLoopWaits) || !sp_event_enabled(SP_CLASS_FRAME, SP_EVENT_TRACE)) break;
            uint64_t entry = atomic_load(&turnEntry);
            uint64_t now = sp_mono_ns();
            if (entry == 0 || now - entry < kSampleIntervalNs) continue;
            uintptr_t link = 0;
            int depth = readMainStack(frames, kSampleFrames, &link);
            // The turn can end while the stack is read; a sample of the next wait or the next turn belongs to no open turn.
            if (atomic_load(&turnEntry) != entry || atomic_load(&runLoopWaits)) continue;
            if (depth < 0) {
                sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.observe.failed",
                    "{\"source\":\"stall_watch.samples\",\"kind\":\"sample\",\"reason\":\"thread_suspend or thread_get_state of the main thread failed\"}");
                continue;
            }
            depth = addLinkFrame(frames, depth, kSampleFrames, link);
            storeSample(entry, now, frames, depth);
            sp_observe_delivered("stall_watch.samples");
        }
    }
    return NULL;
}

// The timers that are due at a wake. No event of the system names the callout that a wake of the run loop runs, and a turn shorter
// than a millisecond has no sample. While the class lifecycle stores its trace events, the main thread copies the description of the
// main run loop (CFCopyDescription) at each start of a wait, which lists each timer of each mode with its next fire time in mach
// ticks and the name of its callout, and the end of the next turn stores the timers whose fire time had come at its wake as
// `native.main.due`. The copy runs on the main thread because the description reads each timer, which only the thread of the run
// loop keeps alive: a copy on another thread read a timer that the main thread released and ended the process. The description is
// the format that CoreFoundation prints for a run loop, which no interface provides otherwise.
// The copy costs time in proportion to the timers of the run loop, and a window with web views holds many of them, so a copy at
// every wait took most of the main thread while a window reloaded. The watch therefore copies the description only when the time since
// the end of its last copy is at least kDescriptionShare times the cost of that copy, which keeps the copies below a tenth of the main
// thread; a wait without a copy leaves the next turn without a record of its due timers.
// The timers described at the start of the wait before the current turn, or nil; main thread only.
static NSArray<NSDictionary *> *describedTimers;
static const uint64_t kDescriptionShare = 9;
// The end and the cost of the last copy, and the time that every copy took; main thread only.
static uint64_t describedEnd, describedCost;
static _Atomic uint64_t describedTotal;

uint64_t sp_stall_description_ns_for_test(void) { return atomic_load(&describedTotal); }

static NSArray<NSDictionary *> *timersOfMainRunLoop(void) {
    static NSRegularExpression *timer;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        timer = [[NSRegularExpression alloc] initWithPattern:@"<CFRunLoopTimer (0x[0-9a-f]+) [^\\n]*?next fire date = [^\\n]*?@ ([0-9]+)\\), callout = ([^\\n]*?) \\(0x"
            options:0 error:NULL];
    });
    CFStringRef copied = CFCopyDescription(CFRunLoopGetMain());
    NSString *text = (NSString *)copied;
    NSMutableDictionary<NSString *, NSDictionary *> *timers = [NSMutableDictionary dictionary];
    for (NSTextCheckingResult *match in [timer matchesInString:text options:0 range:NSMakeRange(0, text.length)]) {
        timers[[text substringWithRange:[match rangeAtIndex:1]]] = @{
            @"fire": @(strtoull([text substringWithRange:[match rangeAtIndex:2]].UTF8String, NULL, 10)),
            @"callout": [text substringWithRange:[match rangeAtIndex:3]],
        };
    }
    CFRelease(copied);
    sp_observe_delivered("stall_watch.descriptions");
    return timers.allValues;
}

// Stores the timers due at the wake entry of the turn that ends, from the description of the wait before that turn, and describes the
// wait that starts. Main thread, at the start of a wait.
static void storeDue(uint64_t entry) {
    if (!sp_event_enabled(SP_CLASS_LIFECYCLE, SP_EVENT_TRACE)) {
        [describedTimers release];
        describedTimers = nil;
        return;
    }
    @autoreleasepool {
        if (entry != 0 && describedTimers && sp_event_gate(SP_CLASS_LIFECYCLE, SP_EVENT_TRACE)) {
            static mach_timebase_info_data_t base;
            if (base.denom == 0) mach_timebase_info(&base);
            uint64_t wake = entry * base.denom / base.numer;
            NSMutableArray<NSString *> *due = [NSMutableArray array];
            for (NSDictionary *timer in describedTimers) {
                if ([timer[@"fire"] unsignedLongLongValue] <= wake) [due addObject:timer[@"callout"]];
            }
            NSData *json = sp_json_data(@{@"entry_ns": [NSString stringWithFormat:@"%llu", (unsigned long long)entry],
                @"timers": due}, 0, NULL);
            if (json) {
                NSString *text = [[[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding] autorelease];
                sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_TRACE, "native.main.due", text.UTF8String);
            } else {
                sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.observe.failed",
                    "{\"source\":\"stall_watch.timers\",\"kind\":\"timers\",\"reason\":\"the due timers are not JSON\"}");
            }
        }
        [describedTimers release];
        describedTimers = nil;
        uint64_t start = sp_mono_ns();
        if (describedEnd != 0 && start - describedEnd < kDescriptionShare * describedCost) return;
        describedTimers = [timersOfMainRunLoop() retain];
        describedEnd = sp_mono_ns();
        describedCost = describedEnd - start;
        atomic_fetch_add(&describedTotal, describedCost);
    }
}

static void observeRunLoop(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        runLoopWoke = dispatch_semaphore_create(0);
        sampleWake = dispatch_semaphore_create(0);
        sp_observe_counter("stall_watch.descriptions", SP_OBSERVE_COUNT, "the descriptions of the main run loop copied at a start of a wait");
        sp_observe_counter("stall_watch.samples", SP_OBSERVE_COUNT, "the stacks of the main thread read in turns of at least one millisecond");
        pthread_t sampler;
        int started = pthread_create(&sampler, NULL, sampleMainThread, NULL);
        if (started == 0) {
            pthread_detach(sampler);
        } else {
            char reason[96];
            snprintf(reason, sizeof reason, "{\"source\":\"stall_watch.samples\",\"kind\":\"thread\",\"reason\":\"pthread_create %d\"}", started);
            sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.observe.failed", reason);
        }
        // Each turn that ends in a wait is counted once, as a turn of the recording of a check or as another turn, so the records
        // tell the wakes that a recording causes from the wakes of work; the wakes and the waits themselves are only counted.
        sp_observe_counter("stall_watch.turns", SP_OBSERVE_COUNT, "the turns of the main run loop that ran no work of a recording");
        sp_observe_counter("stall_watch.capture_turns", SP_OBSERVE_COUNT, "the turns of the main run loop that ran work of a recording");
        // The orders put the wait between every other observer of the turn, because a commit of Core Animation runs before the wait
        // and a blocked commit is a stall, and so is whatever runs right after a wake.
        sp_observe_run_loop("stall_watch.waits", SP_OBSERVE_STORED, CFRunLoopGetMain(), kCFRunLoopBeforeWaiting, true, LONG_MAX, ^{
            uint64_t now = sp_mono_ns();
            atomic_store(&lastAnswer, now);
            atomic_store(&runLoopWaits, true);
            bool capture = atomic_exchange(&captureWork, false);
            uint64_t entry = atomic_load(&turnEntry);
            storeTurn(now, capture);
            storeDue(entry);
            sp_observe_delivered(capture ? "stall_watch.capture_turns" : "stall_watch.turns");
        });
        sp_observe_run_loop("stall_watch.wakes", SP_OBSERVE_STORED, CFRunLoopGetMain(), kCFRunLoopAfterWaiting, true, LONG_MIN, ^{
            uint64_t now = sp_mono_ns();
            atomic_store(&lastAnswer, now);
            atomic_store(&turnEntry, now);
            atomic_store(&runLoopWaits, false);
            wakeBlockedThreads();
            noteMainThread();
            if (sp_event_enabled(SP_CLASS_FRAME, SP_EVENT_TRACE)) {
                dispatch_semaphore_signal(sampleWake);
            }
        });
        // The observers are added from the thread of the watch, and a run loop that already waits reports no wait until its next
        // turn; a heartbeat wakes no run loop that it reads awake, so the watch wakes the run loop once, and its turn ends in a wait
        // that the observer of the waits reads.
        CFRunLoopWakeUp(CFRunLoopGetMain());
    });
}

// Sends the block of a heartbeat to the main run loop and returns whether the run loop waited right before the send. A heartbeat
// that the watch decided while it read the run loop awake does not wake the run loop: a run loop that turns runs the block in that
// turn or the next, and a run loop that started its wait between the read and the send runs it at its next wake, so the heartbeat
// adds no turn to an idle run loop, and the next heartbeat reads the wait. Only the fault injection of the checks, a send that the
// watch decides in a wait (inWaitInjection), wakes the run loop and is counted as a send into a wait.
static bool sendHeartbeat(bool inWaitInjection) {
    CFRunLoopRef loop = CFRunLoopGetMain();
    CFRunLoopPerformBlock(loop, kCFRunLoopCommonModes, ^{
        atomic_store(&lastAnswer, sp_mono_ns());
        atomic_fetch_add(&heartbeatsAnswered, 1);
    });
    atomic_fetch_add(&heartbeatsSent, 1);
    bool inWait = atomic_load(&runLoopWaits);
    if (inWaitInjection) {
        if (inWait) atomic_fetch_add(&heartbeatsSentInWait, 1);
        CFRunLoopWakeUp(loop);
    }
    return inWait;
}

void sp_stall_heartbeat(uint64_t *now, uint64_t *answered) {
    observeRunLoop();
    uint64_t sent = sp_mono_ns();
    uint64_t none = 0;
    atomic_compare_exchange_strong(&lastAnswer, &none, sent);
    if (atomic_load(&runLoopWaits)) {
        uint64_t waitStarted = atomic_load(&lastAnswer);
        *now = waitStarted;
        *answered = waitStarted;
        return;
    }
    blocked_hook hook = atomic_load_explicit(&sendHook, memory_order_acquire);
    if (hook) hook();
    sendHeartbeat(false);
    *now = sent;
    *answered = atomic_load(&lastAnswer);
}

void sp_stall_await_awake(void) {
    observeRunLoop();
    uint64_t setting = atomic_load(&sendInNextWaitSetting);
    if (atomic_load(&runLoopWaits) && atomic_exchange(&sendInNextWait, false)) {
        // Another source can wake the run loop between the state read above and the send, and the send then reaches no wait: the
        // fault was not made, so the injection stays set for the next wait unless the checks changed it meanwhile.
        if (!sendHeartbeat(true)) {
            bool cleared = false;
            if (atomic_load(&sendInNextWaitSetting) == setting) atomic_compare_exchange_strong(&sendInNextWait, &cleared, true);
        }
        return;
    }
    while (atomic_load(&runLoopWaits)) {
        atomic_fetch_add(&blockedThreads, 1);
        blocked_hook hook = atomic_load_explicit(&blockedHook, memory_order_acquire);
        if (hook) hook();
        // A wake between the check above and the addition did not count this thread, so it signals for itself.
        if (!atomic_load(&runLoopWaits)) wakeBlockedThreads();
        dispatch_semaphore_wait(runLoopWoke, DISPATCH_TIME_FOREVER);
    }
}

void sp_stall_set_blocked_hook_for_test(void (*blocked)(void)) {
    atomic_store_explicit(&blockedHook, blocked, memory_order_release);
}

void sp_stall_set_send_hook_for_test(void (*send)(void)) {
    atomic_store_explicit(&sendHook, send, memory_order_release);
}

void sp_stall_counts(uint64_t *sent, uint64_t *sent_in_wait, uint64_t *answered) {
    *sent = atomic_load(&heartbeatsSent);
    *sent_in_wait = atomic_load(&heartbeatsSentInWait);
    *answered = atomic_load(&heartbeatsAnswered);
}

void sp_stall_set_send_in_next_wait_for_test(bool send) {
    atomic_fetch_add(&sendInNextWaitSetting, 1);
    atomic_store(&sendInNextWait, send);
}

int sp_stall_schedule(int32_t *priority, uint64_t *cpu_ns) {
    struct proc_taskinfo task;
    errno = 0;
    if (proc_pidinfo(getpid(), PROC_PIDTASKINFO, 0, &task, sizeof task) != (int)sizeof task) return errno != 0 ? errno : EIO;
    struct rusage usage;
    if (getrusage(RUSAGE_SELF, &usage) != 0) return errno;
    uint64_t user = (uint64_t)usage.ru_utime.tv_sec * 1000000000ull + (uint64_t)usage.ru_utime.tv_usec * 1000ull;
    uint64_t system = (uint64_t)usage.ru_stime.tv_sec * 1000000000ull + (uint64_t)usage.ru_stime.tv_usec * 1000ull;
    *priority = task.pti_priority;
    *cpu_ns = user + system;
    return 0;
}

// The state of the main thread at the moment of the call, which the stall watch of a host stores when it finds a stall: whether the
// run loop waits, the time since the wake that started the running turn, and the frames of the main thread, read as the sampler
// reads them. It writes JSON into buffer and returns its length, or the length that it needs when size is too small, or -1 when the
// main thread is not known yet or its state cannot be read.
int32_t sp_stall_main_stack(char *buffer, int32_t size) {
    enum { kMomentFrames = 64 };
    if (mainThread == MACH_PORT_NULL || pthread_main_np()) return -1;
    uintptr_t frames[kMomentFrames];
    uintptr_t link = 0;
    uint64_t entry = atomic_load(&turnEntry);
    bool waits = atomic_load(&runLoopWaits);
    uint64_t now = sp_mono_ns();
    int depth = readMainStack(frames, kMomentFrames, &link);
    if (depth < 0) return -1;
    depth = addLinkFrame(frames, depth, kMomentFrames, link);
    @autoreleasepool {
        NSDictionary *fields = @{@"waits": @(waits),
            @"turn_ms": @(waits || entry == 0 || now < entry ? 0 : (now - entry) / 1000000),
            @"frames": frameNames(frames, depth)};
        NSData *json = sp_json_data(fields, 0, NULL);
        if (!json) return -1;
        if ((NSUInteger)size < json.length + 1) return (int32_t)json.length + 1;
        memcpy(buffer, json.bytes, json.length);
        buffer[json.length] = 0;
        return (int32_t)json.length;
    }
}
