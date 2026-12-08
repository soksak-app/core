//! Tests of the file watches of the views of a window (docs/spec/native-surfaces.md#file-watches). Each test watches real files
//! through the file watch library and carries the contract row that it checks.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::file_watches::{FileWatches, Post, View, change_message};
use crate::test_folder::Folder;

/// The wait for the event of a change, and the wait in which no event may arrive.
const BOUND: Duration = Duration::from_secs(10);
const QUIET: Duration = Duration::from_millis(500);

/// One post of a change: the view document and the watch.
type Change = (View, u64);

/// The file watches of a window whose posts arrive on the returned receiver as (view, watch).
fn file_watches() -> (FileWatches, Sender<Change>, Receiver<Change>) {
    let (sender, receiver) = channel();
    (
        FileWatches::new(Arc::new(|_: &View, _: String| {})),
        sender,
        receiver,
    )
}

/// The post of a view document, which sends each change to posts.
fn post_to(posts: &Sender<(View, u64)>, view: &View) -> impl FnOnce() -> Post {
    let posts = posts.clone();
    let view = view.clone();
    move || {
        Arc::new(move |watch: u64, delivered: Box<dyn FnOnce() + Send>| {
            delivered();
            posts
                .send((view.clone(), watch))
                .expect("each test ends its watchers before it drops the receiver");
        })
    }
}

fn view(surface: &str, generation: u64) -> View {
    View {
        surface: surface.to_string(),
        generation,
    }
}

/// The real path of the folder of the test, which a watch names.
fn real(folder: &Folder) -> PathBuf {
    dunce::canonicalize(folder.path()).expect("the real path of the test folder")
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).expect("write a watched file");
}

/// Waits for the post of want, taking the posts of other changes before it.
fn expect_post(posts: &Receiver<(View, u64)>, want: (View, u64)) {
    let deadline = Instant::now() + BOUND;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        // timer bound file watch post: a change that gives no event fails the test instead of waiting for the limit of the runner.
        match posts.recv_timeout(left) {
            Ok(got) if got == want => return,
            Ok(_) => {}
            Err(_) => panic!("no post of {want:?}"),
        }
    }
}

/// Fails when a post names view within the quiet time.
fn expect_no_post(posts: &Receiver<(View, u64)>, ended: &View) {
    let deadline = Instant::now() + QUIET;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        // timer bound file watch quiet: the absence of a post is judged within a bound, as the quiet expectation of the cases does.
        match posts.recv_timeout(left) {
            Ok((got, watch)) => assert_ne!(
                &got, ended,
                "a post named {ended:?} after its end: watch {watch}"
            ),
            Err(_) => return,
        }
    }
}

/// Takes the posts that wait, so a later expectation is judged by its own change.
fn drain(posts: &Receiver<(View, u64)>) {
    while posts.try_recv().is_ok() {}
}

// contract: files.watch.answers-after-the-system-holds-the-paths
#[test]
fn a_file_watch_answers_after_the_system_holds_the_paths_and_posts_each_change() {
    let (files, sender, posts) = file_watches();
    let folder = Folder::new();
    let file = real(&folder).join("notes.md");
    write(&file, "a");
    let document = view("s1", 1);
    let watch = files
        .watch(
            &document,
            std::slice::from_ref(&file),
            false,
            post_to(&sender, &document),
        )
        .expect("watch");
    assert!(watch > 0, "the watch is not a positive integer");
    write(&file, "b");
    expect_post(&posts, (document, watch));
    files.end_window();
}

// contract: files.watch.event-names-only-the-watch
#[test]
fn the_file_change_event_names_only_the_watch() {
    assert_eq!(
        change_message(7).to_string(),
        r#"{"data":{"watch":7},"event":"files.changed","sok":1}"#
    );
}

// contract: files.watch.same-paths-answer-the-same-watch
#[test]
fn the_same_paths_of_a_view_document_answer_the_same_watch() {
    let (files, sender, posts) = file_watches();
    let folder = Folder::new();
    let root = real(&folder);
    let document = view("s1", 1);
    let paths = std::slice::from_ref(&root);
    let first = files
        .watch(&document, paths, true, post_to(&sender, &document))
        .expect("first watch");
    let second = files
        .watch(&document, paths, true, post_to(&sender, &document))
        .expect("second watch");
    assert_eq!(first, second);
    files.unwatch(&document, first).expect("first unwatch");
    write(&root.join("a.txt"), "a");
    expect_post(&posts, (document.clone(), first));
    files.unwatch(&document, first).expect("second unwatch");
    assert_eq!(
        files.unwatch(&document, first),
        Err(format!("file watch: no watch {first}"))
    );
    assert_eq!(
        files.unwatch(&view("s2", 1), first),
        Err(format!("file watch: no watch {first}"))
    );
    files.end_window();
}

// contract: files.watch.refuses-paths-the-library-refuses
#[test]
fn a_file_watch_refuses_the_paths_that_the_library_refuses() {
    let (files, sender, _posts) = file_watches();
    let document = view("s1", 1);
    // The paths that are not clean are absolute paths of the system, under a folder of the test, with a .. segment or a final
    // separator of the system.
    let folder = Folder::new();
    let notes = folder.path().join("notes").display().to_string();
    let separator = std::path::MAIN_SEPARATOR_STR;
    let dotted = format!("{notes}{separator}..{separator}a.md");
    let ended = format!("{notes}{separator}");
    for (paths, want) in [
        (vec![], "file watch: no paths".to_string()),
        (
            vec![PathBuf::from("notes/a.md")],
            "file watch: notes/a.md is not an absolute path".to_string(),
        ),
        (
            vec![PathBuf::from(&dotted)],
            format!("file watch: {dotted} is not a clean path"),
        ),
        (
            vec![PathBuf::from(&ended)],
            format!("file watch: {ended} is not a clean path"),
        ),
    ] {
        assert_eq!(
            files.watch(&document, &paths, false, post_to(&sender, &document)),
            Err(want)
        );
    }
    files.end_window();
}

// contract: files.watch.missing-path-is-taken-over
#[test]
fn a_file_watch_of_a_missing_path_posts_its_appearance() {
    let (files, sender, posts) = file_watches();
    let folder = Folder::new();
    let root = real(&folder);
    let missing = root.join("later").join("notes.md");
    let document = view("s1", 1);
    let watch = files
        .watch(
            &document,
            std::slice::from_ref(&missing),
            false,
            post_to(&sender, &document),
        )
        .expect("watch");
    std::fs::create_dir(root.join("later")).expect("create the folder");
    write(&missing, "a");
    expect_post(&posts, (document, watch));
    files.end_window();
}

// contract: files.watch.view-end-closes-the-watcher
#[test]
fn the_end_of_a_view_document_closes_its_watcher() {
    let (files, sender, posts) = file_watches();
    let folder = Folder::new();
    let root = real(&folder);
    let paths = std::slice::from_ref(&root);
    let ended = view("s1", 1);
    let next = view("s1", 2);
    files
        .watch(&ended, paths, false, post_to(&sender, &ended))
        .expect("watch");
    files.end_view(&ended);
    write(&root.join("a.txt"), "a");
    expect_no_post(&posts, &ended);
    assert_eq!(
        files.watch(&ended, paths, false, post_to(&sender, &ended)),
        Err("file watch: surface s1 has no view of generation 1".to_string())
    );
    let watch = files
        .watch(&next, paths, false, post_to(&sender, &next))
        .expect("watch of the next document");
    drain(&posts);
    write(&root.join("b.txt"), "b");
    expect_post(&posts, (next, watch));
    files.end_window();
}

// contract: files.watch.surface-close-closes-the-watchers
#[test]
fn the_close_of_a_surface_closes_the_watchers_of_its_documents() {
    let (files, sender, posts) = file_watches();
    let folder = Folder::new();
    let root = real(&folder);
    let paths = std::slice::from_ref(&root);
    let closed = view("s1", 3);
    let open = view("s2", 1);
    files
        .watch(&closed, paths, false, post_to(&sender, &closed))
        .expect("watch");
    let watch = files
        .watch(&open, paths, false, post_to(&sender, &open))
        .expect("watch");
    files.end_surface("s1");
    write(&root.join("a.txt"), "a");
    expect_post(&posts, (open, watch));
    expect_no_post(&posts, &closed);
    assert_eq!(
        files.watch(&closed, paths, false, post_to(&sender, &closed)),
        Err("file watch: surface s1 has no view of generation 3".to_string())
    );
    files.end_window();
}

// contract: files.watch.surface-close-closes-the-watchers
#[test]
fn a_placement_that_leaves_a_surface_out_closes_its_watchers() {
    let (files, sender, posts) = file_watches();
    let folder = Folder::new();
    let root = real(&folder);
    let paths = std::slice::from_ref(&root);
    let left = view("s1", 1);
    let kept = view("s2", 1);
    files
        .watch(&left, paths, false, post_to(&sender, &left))
        .expect("watch");
    let watch = files
        .watch(&kept, paths, false, post_to(&sender, &kept))
        .expect("watch");
    files.retain(&["s2"]);
    write(&root.join("a.txt"), "a");
    expect_post(&posts, (kept, watch));
    expect_no_post(&posts, &left);
    files.end_window();
}

// contract: files.watch.window-close-closes-the-watchers
#[test]
fn the_end_of_a_window_closes_every_watcher() {
    let (files, sender, posts) = file_watches();
    let folder = Folder::new();
    let root = real(&folder);
    let paths = std::slice::from_ref(&root);
    let document = view("s1", 1);
    files
        .watch(&document, paths, false, post_to(&sender, &document))
        .expect("watch");
    files.end_window();
    write(&root.join("a.txt"), "a");
    expect_no_post(&posts, &document);
    let later = view("s9", 1);
    assert_eq!(
        files.watch(&later, paths, false, post_to(&sender, &later)),
        Err("file watch: surface s9 has no view of generation 1".to_string())
    );
}

// contract: files.watch.each-view-document-has-its-own-watches
#[test]
fn each_view_document_has_its_own_watches() {
    let (files, sender, posts) = file_watches();
    let folder = Folder::new();
    let root = real(&folder);
    let paths = std::slice::from_ref(&root);
    let first = view("s1", 1);
    let second = view("s2", 1);
    let first_watch = files
        .watch(&first, paths, false, post_to(&sender, &first))
        .expect("watch");
    let second_watch = files
        .watch(&second, paths, false, post_to(&sender, &second))
        .expect("watch");
    files.unwatch(&first, first_watch).expect("unwatch");
    write(&root.join("a.txt"), "a");
    expect_post(&posts, (second, second_watch));
    expect_no_post(&posts, &first);
    files.end_window();
}
