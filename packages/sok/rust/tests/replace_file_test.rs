//! Checks the file replacement of the platform on each system: a replacement moves over a file that a reader holds, and shared
//! reads during replacements each read one whole content (docs/spec/cli.md#operating-systems).

#[path = "support/folder.rs"]
mod folder;

use std::io::Write;

use folder::Folder;
use soksak_sok::platform;

/// Writes content into a new file beside path through the platform and answers its name.
fn replacement(path: &std::path::Path, content: &[u8]) -> std::path::PathBuf {
    let (mut file, name) = platform::current()
        .expect("select platform")
        .create_replacement_file(path)
        .expect("create a replacement file");
    file.write_all(content).expect("write the replacement file");
    name
}

// A replacement moves the new file over a file that a shared open of another reader holds, and that open keeps reading the earlier
// content while the path names the new one (docs/spec/cli.md#operating-systems).
// contract: cli.files.replace-over-a-held-file
#[test]
fn a_replace_moves_over_a_file_that_a_reader_holds() {
    use std::io::Read;
    let folder = Folder::new("replace-held-file");
    let path = folder.path().join("log-policy.json");
    std::fs::write(&path, "earlier").expect("write the earlier file");
    let platform = platform::current().expect("select platform");
    let mut held = platform
        .open_shared_file(&path)
        .expect("open the earlier file");
    platform
        .replace_file(&replacement(&path, b"new"), &path)
        .unwrap_or_else(|error| panic!("the replace over a held file failed: {error}"));
    let mut read = String::new();
    held.read_to_string(&mut read).expect("read the held open");
    assert_eq!(read, "earlier", "the held open reads the earlier content");
    drop(held);
    assert_eq!(
        platform::read_shared_file(&path).expect("read the path"),
        b"new",
        "the path reads the new content"
    );
}

// Shared reads of a file that another thread replaces again and again each read one whole content, and no replace fails
// (docs/spec/cli.md#operating-systems).
// contract: cli.files.shared-read-during-a-replace
#[test]
fn a_shared_read_during_replaces_reads_one_whole_content() {
    let folder = Folder::new("shared-read-replace");
    let path = folder.path().join("workspace.json");
    let contents = [vec![b'a'; 4096], vec![b'b'; 8192]];
    std::fs::write(&path, &contents[0]).expect("write the first content");
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let writer = {
        let (path, contents, done) = (path.clone(), contents.clone(), done.clone());
        std::thread::spawn(move || {
            let result = (0..200).try_for_each(|i| {
                let name = replacement(&path, &contents[i % 2]);
                platform::replace_file(&name, &path)
            });
            done.store(true, std::sync::atomic::Ordering::SeqCst);
            result
        })
    };
    let mut reads = 0;
    let mut failure = None;
    loop {
        let finished = done.load(std::sync::atomic::Ordering::SeqCst);
        match platform::read_shared_file(&path) {
            Ok(read) if read == contents[0] || read == contents[1] => reads += 1,
            Ok(read) => {
                failure = Some(format!(
                    "a read during the replaces read {} bytes of no whole content",
                    read.len()
                ));
                break;
            }
            Err(error) => {
                failure = Some(format!("a read during the replaces failed: {error}"));
                break;
            }
        }
        if finished {
            break;
        }
    }
    let replaced = writer.join().expect("the replacing thread");
    if let Some(failure) = failure {
        panic!("{failure}");
    }
    if let Err(error) = replaced {
        panic!("a replace during the reads failed: {error}");
    }
    assert!(reads > 0, "no read ran during the replaces");
}
