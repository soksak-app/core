//! The kqueue watch of a file of the macOS module: the creation, the write and the removal of the watched file each notify, and the
//! stop of the watch ends its thread.

use std::sync::Arc;
use std::sync::mpsc;

use super::file_watch::watch_file;

// The watch of a file that does not exist yet notifies its creation, a write to it and its removal, and the stop returns after the
// thread of the watch ended; a file in a folder that does not exist is refused with the folder.
// contract: log.policy.file-is-watched
#[test]
fn the_watch_notifies_the_creation_the_write_and_the_removal_of_the_file() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let file = folder.path().join("log-policy.json");
    let (sender, notified) = mpsc::channel();
    let stop = watch_file(
        &file,
        Arc::new(move || {
            // The stop of the watch ends its thread before the test drops the receiver.
            sender
                .send(())
                .expect("the test receives the notifications until it stopped the watch");
        }),
    )
    .expect("the watch of the file");
    for (step, change) in [
        (
            "creation",
            Box::new(|| std::fs::write(&file, "{}\n")) as Box<dyn Fn() -> std::io::Result<()>>,
        ),
        (
            "write",
            Box::new(|| std::fs::write(&file, "{\"level\":1}\n")),
        ),
        ("removal", Box::new(|| std::fs::remove_file(&file))),
    ] {
        while notified.try_recv().is_ok() {}
        change().unwrap_or_else(|error| panic!("the {step} of the file: {error}"));
        notified
            .recv()
            .unwrap_or_else(|_| panic!("the watch ended before it notified the {step}"));
    }
    stop();
    let missing = folder.path().join("missing").join("log-policy.json");
    let answer = watch_file(&missing, Arc::new(|| {}));
    assert!(
        matches!(&answer, Err(error) if error.contains(&format!("{} does not exist", folder.path().join("missing").display()))),
        "the watch of a file in a missing folder answered {:?}",
        answer.as_ref().map(|_| ())
    );
}
