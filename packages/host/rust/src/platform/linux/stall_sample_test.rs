use std::sync::mpsc;

use super::super::Platform;
use super::Linux;

// The native library runs one sample of the threads of the process at a time and refuses a sample while another runs
// (docs/spec/hosts.md#linux-thread-sample), and the test harness runs the tests of the binary on threads of their own at once, so
// the tests that sample take this lock.
static SAMPLE: std::sync::Mutex<()> = std::sync::Mutex::new(());

// The sample of a stall writes, for one second, the kernel state and the stack of every thread of the process except the thread
// that samples, so a thread that waits is in the file with its name (docs/spec/hosts.md#linux-thread-sample).
// contract: platform.linux.stall-sample-writes-every-thread
#[test]
fn the_sample_of_a_stall_writes_the_state_and_the_stack_of_every_thread() {
    let _sample = SAMPLE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (release, wait) = mpsc::channel::<()>();
    let (started, ready) = mpsc::channel::<i32>();
    let waiting = std::thread::Builder::new()
        .name("sampled-waits".into())
        .spawn(move || {
            // SAFETY: gettid takes no arguments.
            started.send(unsafe { libc::gettid() }).unwrap();
            wait.recv().unwrap();
        })
        .unwrap();
    let tid = ready.recv().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("stall.txt");
    let sampled = Linux.sample_threads(&path);
    release.send(()).unwrap();
    waiting.join().unwrap();
    sampled.unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with(&format!("Sample of process {} for ", std::process::id())),
        "{text}"
    );
    let section = text
        .split("\n\n")
        .find(|section| section.starts_with(&format!("Thread {tid} ")))
        .unwrap_or_else(|| panic!("no section of the thread {tid}: {text}"));
    assert!(section.contains("sampled-waits"), "{section}");
    assert!(section.contains("\n  Kernel: "), "{section}");
    assert!(section.contains("\n  Stack in "), "{section}");
}

// A file that cannot be written fails the sample with an error that names the file.
// contract: platform.linux.stall-sample-to-an-unwritable-file-names-it
#[test]
fn a_file_that_cannot_be_written_fails_the_sample_and_names_the_file() {
    let _sample = SAMPLE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = std::path::Path::new("/proc/stall-sample-test/missing.txt");
    let error = Linux.sample_threads(path).unwrap_err();
    assert!(
        error.contains("/proc/stall-sample-test/missing.txt"),
        "{error}"
    );
}
