//! The heartbeat and the sample of a stall of the host on Windows (docs/spec/logging.md, stalls). The heartbeat is a message to
//! the task window of the UI thread, which the message loop of the framework dispatches: the dispatch is the answer, on the
//! monotonic clock of `monotonic_ns`. Windows reports the start of the wait of a message loop to no other thread, so
//! `stall_await_awake` returns at once and a heartbeat is also delivered to a UI thread that waits for a message. The sample takes
//! snapshots of the process with `PssCaptureSnapshot`, which captures the context of every thread and a clone of the address
//! space in one call, so the threads of the process run on while the stacks are read from the clone and no thread stays suspended
//! while this thread allocates; dbghelp walks each stack (`StackWalk64`) and names its frames.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ::windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, FILETIME, HANDLE, HMODULE};
use ::windows::Win32::System::Diagnostics::Debug::{
    ADDRESS64, AddrModeFlat, CONTEXT, STACKFRAME64, SYMBOL_INFOW, StackWalk64, SymCleanup,
    SymFromAddrW, SymFunctionTableAccess64, SymGetModuleBase64, SymInitializeW, SymSetOptions,
};
use ::windows::Win32::System::Diagnostics::ProcessSnapshotting::{
    HPSS, HPSSWALK, PSS_CAPTURE_THREAD_CONTEXT, PSS_CAPTURE_THREADS, PSS_CAPTURE_VA_CLONE,
    PSS_QUERY_VA_CLONE_INFORMATION, PSS_THREAD_ENTRY, PSS_THREAD_FLAGS_TERMINATED,
    PSS_VA_CLONE_INFORMATION, PSS_WALK_THREADS, PssCaptureSnapshot, PssFreeSnapshot,
    PssQuerySnapshot, PssWalkMarkerCreate, PssWalkMarkerFree, PssWalkSnapshot,
};
use ::windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use ::windows::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_AMD64;
use ::windows::Win32::System::Threading::{GetCurrentProcess, GetPriorityClass, GetProcessTimes};
use ::windows::core::PCWSTR;

/// Whether a heartbeat waits for the UI thread.
static PENDING: AtomicBool = AtomicBool::new(false);
/// The time of the last answer, or of the first heartbeat while none was answered.
static ANSWERED: AtomicU64 = AtomicU64::new(0);

/// Posts a heartbeat to the task window of the UI thread unless one waits there, and returns the time of the call and the time
/// of the last answer. A heartbeat that cannot be posted, before the UI thread started or with a full message queue, is an error
/// record, and the answer stays late as for a UI thread that does not run.
pub fn stall_heartbeat() -> Result<(u64, u64), String> {
    let now = super::events::monotonic_ns()?;
    // Only the first heartbeat sets the time: the exchange fails and leaves the stored time when an answer or an earlier heartbeat
    // stored one, and that failure is the state that the heartbeat asks for.
    if let Err(_stored) = ANSWERED.compare_exchange(0, now, Ordering::SeqCst, Ordering::SeqCst) {}
    if !PENDING.swap(true, Ordering::SeqCst)
        && let Err(error) = super::ui_thread::post_stall_heartbeat()
    {
        // The answer stays late, as for a UI thread that does not run, and the watch records the stall.
        PENDING.store(false, Ordering::SeqCst);
        crate::application_log::log_error("stall heartbeat", error);
    }
    Ok((now, ANSWERED.load(Ordering::SeqCst)))
}

/// The answer of the UI thread to the message of the heartbeat.
pub(super) fn answer_stall_heartbeat() {
    match super::events::monotonic_ns() {
        Ok(now) => ANSWERED.store(now, Ordering::SeqCst),
        Err(error) => crate::application_log::log_error("stall heartbeat", error),
    }
    PENDING.store(false, Ordering::SeqCst);
}

/// Returns at once: Windows reports the start of the wait of a message loop to no other thread, so the watch cannot block
/// through that wait.
pub fn stall_await_awake() -> Result<(), String> {
    Ok(())
}

/// The base priority of the priority class of a process (`GetPriorityClass`): 4 for the idle class, in which the system runs a
/// process in the background, and 8 for the normal class.
fn base_priority(class: u32) -> Option<i32> {
    match class {
        0x40 => Some(4),
        0x4000 => Some(6),
        0x20 => Some(8),
        0x8000 => Some(10),
        0x80 => Some(13),
        0x100 => Some(24),
        _ => None,
    }
}

/// The base priority of the priority class of this process and the processor time, user and kernel, of its threads in
/// nanoseconds.
pub fn stall_schedule() -> Result<(i32, u64), String> {
    // SAFETY: the pseudo handle of the current process needs no close.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: the call reads the class of the process.
    let class = unsafe { GetPriorityClass(process) };
    if class == 0 {
        return Err(format!(
            "process schedule: GetPriorityClass: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let priority = base_priority(class)
        .ok_or_else(|| format!("process schedule: unknown priority class {class:#x}"))?;
    let (mut creation, mut exit, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: the four times live during the call.
    unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) }
        .map_err(|error| format!("process schedule: GetProcessTimes: {error}"))?;
    let units =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Ok((priority, (units(kernel) + units(user)) * 100))
}

/// The number of snapshots of a sample, and the time between their starts, so a sample lasts one second.
const SNAPSHOTS: u32 = 10;
const SNAPSHOT_EVERY: Duration = Duration::from_millis(100);
/// The most frames that a walk reads of one stack.
const FRAMES: usize = 128;
/// CONTEXT_FULL of amd64: the control, integer and floating point registers.
const CONTEXT_FULL: u32 = 0x10000b;
/// SYMOPT_UNDNAME and SYMOPT_DEFERRED_LOADS of dbghelp.
const SYMBOL_OPTIONS: u32 = 0x2 | 0x4;
/// The most characters of the name of a symbol.
const NAME_LENGTH: usize = 256;

/// dbghelp serves one caller at a time, so one sample runs at a time.
static SAMPLE: Mutex<()> = Mutex::new(());

/// The stack of one thread in one snapshot, from the innermost frame out.
struct ThreadSample {
    thread: u32,
    frames: Vec<String>,
}

/// Takes `SNAPSHOTS` snapshots of the threads of this process, one each `SNAPSHOT_EVERY`, and writes the stacks of each thread
/// into path with the number of snapshots that found each stack.
pub fn sample_threads(path: &std::path::Path) -> Result<(), String> {
    if !cfg!(target_arch = "x86_64") {
        return Err(format!(
            "thread sampling reads the context of amd64, and this process runs on {}",
            std::env::consts::ARCH
        ));
    }
    let _sample = SAMPLE
        .lock()
        // default: a sample that a panic ended left no state behind the lock.
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut names = HashMap::new();
    let mut snapshots = Vec::new();
    let start = Instant::now();
    for i in 0..SNAPSHOTS {
        let due = start + SNAPSHOT_EVERY * i;
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            // timer clock stall sample: the snapshots are taken at fixed instants of the clock, which no event of the system marks.
            std::thread::sleep(wait);
        }
        snapshots.push(
            snapshot_threads(&mut names).map_err(|error| format!("thread sampling: {error}"))?,
        );
    }
    std::fs::write(path, sample_text(std::process::id(), &snapshots))
        .map_err(|error| format!("thread sampling: {error}"))
}

/// Writes the snapshots: for each thread, each stack that it had, most frequent first, with the number of snapshots that found
/// it.
fn sample_text(pid: u32, snapshots: &[Vec<ThreadSample>]) -> String {
    let mut threads: BTreeMap<u32, HashMap<&[String], usize>> = BTreeMap::new();
    for snapshot in snapshots {
        for sample in snapshot {
            *threads
                .entry(sample.thread)
                .or_default()
                .entry(&sample.frames)
                .or_default() += 1;
        }
    }
    let mut text = format!(
        "Sample of process {pid}: {} snapshots of every thread, one each {} ms.\n",
        snapshots.len(),
        SNAPSHOT_EVERY.as_millis()
    );
    for (thread, stacks) in threads {
        let count: usize = stacks.values().sum();
        text.push_str(&format!("\nThread {thread}: in {count} snapshots\n"));
        let mut stacks: Vec<_> = stacks.into_iter().collect();
        stacks.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        for (frames, found) in stacks {
            text.push_str(&format!("  {found} of {count}:\n"));
            for frame in frames {
                text.push_str(&format!("    {frame}\n"));
            }
        }
    }
    text
}

/// Frees the snapshot, its walk marker and the symbols of its clone when it ends, and reports the failures of those frees.
struct Snapshot {
    snapshot: HPSS,
    clone: Option<HANDLE>,
    marker: Option<HPSSWALK>,
}

impl Snapshot {
    fn end(self) -> Result<(), String> {
        let mut failures = Vec::new();
        if let Some(marker) = self.marker {
            // SAFETY: the marker was created by PssWalkMarkerCreate and is freed once.
            let code = unsafe { PssWalkMarkerFree(marker) };
            if code != 0 {
                failures.push(format!("PssWalkMarkerFree: error {code}"));
            }
        }
        if let Some(clone) = self.clone {
            // SAFETY: SymInitializeW initialized the symbols of the clone.
            if let Err(error) = unsafe { SymCleanup(clone) } {
                failures.push(format!("SymCleanup: {error}"));
            }
        }
        // SAFETY: the snapshot was captured for the current process and is freed once.
        let code = unsafe { PssFreeSnapshot(GetCurrentProcess(), self.snapshot) };
        if code != 0 {
            failures.push(format!("PssFreeSnapshot: error {code}"));
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    }
}

/// Captures one snapshot and returns the stack of each of its threads, whose frames names names.
fn snapshot_threads(names: &mut HashMap<u64, String>) -> Result<Vec<ThreadSample>, String> {
    let mut snapshot = HPSS::default();
    // SAFETY: the snapshot handle lives during the call.
    let code = unsafe {
        PssCaptureSnapshot(
            GetCurrentProcess(),
            PSS_CAPTURE_VA_CLONE | PSS_CAPTURE_THREADS | PSS_CAPTURE_THREAD_CONTEXT,
            Some(CONTEXT_FULL),
            &mut snapshot,
        )
    };
    if code != 0 {
        return Err(format!("PssCaptureSnapshot: error {code}"));
    }
    let mut held = Snapshot {
        snapshot,
        clone: None,
        marker: None,
    };
    let walked = walk_snapshot(&mut held, names);
    match (walked, held.end()) {
        (Ok(samples), Ok(())) => Ok(samples),
        (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
        (Err(error), Err(ended)) => Err(format!("{error}; {ended}")),
    }
}

/// Walks the threads of the snapshot of held.
fn walk_snapshot(
    held: &mut Snapshot,
    names: &mut HashMap<u64, String>,
) -> Result<Vec<ThreadSample>, String> {
    let mut clone = PSS_VA_CLONE_INFORMATION::default();
    // SAFETY: the buffer is a PSS_VA_CLONE_INFORMATION of the stated length.
    let code = unsafe {
        PssQuerySnapshot(
            held.snapshot,
            PSS_QUERY_VA_CLONE_INFORMATION,
            (&raw mut clone).cast(),
            size_of::<PSS_VA_CLONE_INFORMATION>() as u32,
        )
    };
    if code != 0 {
        return Err(format!("PssQuerySnapshot: error {code}"));
    }
    // SAFETY: the options are flags of dbghelp; the call returns the options that it set.
    unsafe { SymSetOptions(SYMBOL_OPTIONS) };
    // SAFETY: the clone is a process handle that the snapshot holds.
    unsafe { SymInitializeW(clone.VaCloneHandle, PCWSTR::null(), true) }
        .map_err(|error| format!("SymInitializeW: {error}"))?;
    held.clone = Some(clone.VaCloneHandle);
    let mut marker = HPSSWALK::default();
    // SAFETY: the marker handle lives during the call.
    let code = unsafe { PssWalkMarkerCreate(None, &mut marker) };
    if code != 0 {
        return Err(format!("PssWalkMarkerCreate: error {code}"));
    }
    held.marker = Some(marker);
    let mut samples = Vec::new();
    loop {
        let mut entry = PSS_THREAD_ENTRY::default();
        // SAFETY: the buffer is a PSS_THREAD_ENTRY of its length.
        let buffer = unsafe {
            std::slice::from_raw_parts_mut(
                (&raw mut entry).cast::<u8>(),
                size_of::<PSS_THREAD_ENTRY>(),
            )
        };
        // SAFETY: the snapshot and the marker are open.
        let code =
            unsafe { PssWalkSnapshot(held.snapshot, PSS_WALK_THREADS, marker, Some(buffer)) };
        if code == ERROR_NO_MORE_ITEMS.0 {
            return Ok(samples);
        }
        if code != 0 {
            return Err(format!("PssWalkSnapshot: error {code}"));
        }
        // A thread that ended before the snapshot runs no code and has no context, so it has no stack.
        if entry.Flags.0 & PSS_THREAD_FLAGS_TERMINATED.0 != 0 {
            continue;
        }
        let frames = walk_thread(clone.VaCloneHandle, &entry, names)
            .map_err(|error| format!("thread {}: {error}", entry.ThreadId))?;
        samples.push(ThreadSample {
            thread: entry.ThreadId,
            frames,
        });
    }
}

/// The function table of dbghelp for StackWalk64.
unsafe extern "system" fn function_table(process: HANDLE, base: u64) -> *mut core::ffi::c_void {
    // SAFETY: StackWalk64 passes the process whose symbols are initialized.
    unsafe { SymFunctionTableAccess64(process, base) }
}

/// The module base of dbghelp for StackWalk64.
unsafe extern "system" fn module_base(process: HANDLE, address: u64) -> u64 {
    // SAFETY: StackWalk64 passes the process whose symbols are initialized.
    unsafe { SymGetModuleBase64(process, address) }
}

/// Walks the stack of the thread of entry in the clone of the snapshot and names its frames.
fn walk_thread(
    clone: HANDLE,
    entry: &PSS_THREAD_ENTRY,
    names: &mut HashMap<u64, String>,
) -> Result<Vec<String>, String> {
    if entry.ContextRecord.is_null() {
        return Err("the snapshot holds no context of the thread".into());
    }
    if usize::from(entry.SizeOfContextRecord) < size_of::<CONTEXT>() {
        return Err("the context of the thread is not the context of amd64".into());
    }
    // SAFETY: the snapshot holds a context of the stated size at the pointer; StackWalk64 changes the copy.
    let mut context: CONTEXT = unsafe { std::ptr::read_unaligned(entry.ContextRecord) };
    let flat = |offset| ADDRESS64 {
        Offset: offset,
        Segment: 0,
        Mode: AddrModeFlat,
    };
    let mut frame = STACKFRAME64 {
        AddrPC: flat(context.Rip),
        AddrFrame: flat(context.Rbp),
        AddrStack: flat(context.Rsp),
        ..Default::default()
    };
    let mut frames = Vec::new();
    while frames.len() < FRAMES {
        // SAFETY: the frame and the context live during the call, and the clone holds the memory that the walk reads.
        let walked = unsafe {
            StackWalk64(
                u32::from(IMAGE_FILE_MACHINE_AMD64.0),
                clone,
                HANDLE::default(),
                &mut frame,
                (&raw mut context).cast(),
                None,
                Some(function_table),
                Some(module_base),
                None,
            )
        };
        // The walk ends at the outermost frame, which StackWalk64 reports as a failed step or a frame without an address.
        if !walked.as_bool() || frame.AddrPC.Offset == 0 {
            break;
        }
        let pc = frame.AddrPC.Offset;
        let name = names
            .entry(pc)
            .or_insert_with(|| frame_name(clone, pc))
            .clone();
        frames.push(name);
    }
    Ok(frames)
}

/// Names the code address pc as `<module>!<function>+0x<offset>` from the symbols of its module or its exports, which dbghelp
/// reads; an address of no function is `<module>+0x<offset>`, and an address of no module is the address.
fn frame_name(clone: HANDLE, pc: u64) -> String {
    let (module, base) = module_of(pc);
    #[repr(C)]
    struct Symbol {
        info: SYMBOL_INFOW,
        rest: [u16; NAME_LENGTH],
    }
    let mut symbol = Symbol {
        info: SYMBOL_INFOW {
            SizeOfStruct: size_of::<SYMBOL_INFOW>() as u32,
            MaxNameLen: NAME_LENGTH as u32,
            ..Default::default()
        },
        rest: [0; NAME_LENGTH],
    };
    let mut displacement = 0u64;
    // SAFETY: the symbol has room for MaxNameLen characters after its first.
    if unsafe { SymFromAddrW(clone, pc, Some(&mut displacement), &mut symbol.info) }.is_ok() {
        let length = (symbol.info.NameLen as usize).min(NAME_LENGTH);
        // SAFETY: the name starts at Name and continues into rest, which the struct holds after it.
        let name = unsafe { std::slice::from_raw_parts(symbol.info.Name.as_ptr(), length) };
        return format!(
            "{module}!{}+{displacement:#x}",
            String::from_utf16_lossy(name)
        );
    }
    match base {
        0 => format!("{pc:#x}"),
        base => format!("{module}+{:#x}", pc - base),
    }
}

/// The file name and the base of the module that holds pc, which this process and the clone of a snapshot load at the same
/// address, or the address and 0 for an address of no module.
fn module_of(pc: u64) -> (String, u64) {
    let mut module = HMODULE::default();
    // SAFETY: with FROM_ADDRESS the name is an address; the refcount stays.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(pc as *const u16),
            &mut module,
        )
    };
    if found.is_err() {
        // An address of no module, such as code that a runtime generated, is named by itself.
        return (format!("{pc:#x}"), 0);
    }
    let base = module.0 as u64;
    let mut path = vec![0u16; 32_768];
    // SAFETY: the buffer has the length that the slice states.
    let length = unsafe { GetModuleFileNameW(Some(module), &mut path) } as usize;
    if length == 0 {
        // A module whose file name cannot be read is named by its base address.
        return (format!("{base:#x}"), base);
    }
    let path = String::from_utf16_lossy(&path[..length]);
    match path.rfind('\\') {
        Some(separator) => (path[separator + 1..].to_string(), base),
        None => (path, base),
    }
}

#[cfg(test)]
#[path = "stall_sample_test.rs"]
mod tests;
