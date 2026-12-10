//! Tests of the data files of a plugin (docs/spec/native-surfaces.md#data-files, F2043). Each test carries the contract row that it checks.

use std::sync::Arc;

use serde_json::json;

use crate::data_file::{append, read, remove};
use crate::test_folder as folder;

fn mode(path: &std::path::Path) -> u32 {
    crate::platform::current().unwrap().file_mode(path).unwrap() & 0o777
}

// contract: data-file.append.answers-the-offset-and-the-size, data-file.read.answers-the-range
#[test]
fn data_file_appends_and_reads_a_range() {
    let config = folder::Folder::new();
    let path = config.path();
    assert_eq!(
        read(path, "plugin-x", "room.jsonl", 0, 0).unwrap(),
        json!({"text": "", "size": 0})
    );
    let first = "{\"text\":\"안녕\"}\n";
    let second = "{\"text\":\"two\"}\n";
    let size = (first.len() + second.len()) as u64;
    assert_eq!(
        append(path, "plugin-x", "room.jsonl", first).unwrap(),
        json!({"offset": 0, "size": first.len()})
    );
    assert_eq!(
        append(path, "plugin-x", "room.jsonl", second).unwrap(),
        json!({"offset": first.len(), "size": size})
    );
    assert_eq!(
        append(path, "plugin-x", "room.jsonl", "").unwrap(),
        json!({"offset": size, "size": size})
    );
    let files = path.join("plugin-data/plugin-x/files");
    assert_eq!(mode(&files), 0o700);
    assert_eq!(mode(&files.join("room.jsonl")), 0o600);
    assert_eq!(
        read(path, "plugin-x", "room.jsonl", first.len() as u64, size).unwrap(),
        json!({"text": second, "size": size})
    );
    assert_eq!(
        read(path, "plugin-x", "room.jsonl", 0, size).unwrap()["text"],
        format!("{first}{second}")
    );
}

// contract: data-file.append.one-after-the-other
#[test]
fn data_file_appends_one_after_the_other() {
    let config = Arc::new(folder::Folder::new());
    let texts: Vec<String> = (0..32)
        .map(|index| format!("{index:02}:{}\n", "x".repeat(4096)))
        .collect();
    let handles: Vec<_> = texts
        .iter()
        .cloned()
        .map(|text| {
            let config = Arc::clone(&config);
            std::thread::spawn(move || {
                let reply = append(config.path(), "plugin-x", "room.jsonl", &text).unwrap();
                (
                    reply["offset"].as_u64().unwrap(),
                    reply["size"].as_u64().unwrap(),
                    text,
                )
            })
        })
        .collect();
    let mut replies: Vec<(u64, u64, String)> = handles
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    replies.sort_by_key(|reply| reply.0);
    let mut at = 0;
    for (offset, size, text) in replies {
        assert_eq!(
            (offset, size),
            (at, at + text.len() as u64),
            "the append of {}",
            &text[..2]
        );
        assert_eq!(
            read(config.path(), "plugin-x", "room.jsonl", offset, size).unwrap()["text"],
            text.as_str()
        );
        at = size;
    }
}

// contract: data-file.read.refuses-a-range
#[test]
fn data_file_read_refuses_a_range() {
    let config = folder::Folder::new();
    let path = config.path();
    let text = "a안b\n";
    append(path, "plugin-x", "room.jsonl", text).unwrap();
    let size = text.len() as u64;
    for (from, to, message) in [
        (
            0,
            size + 1,
            format!(
                "data file room.jsonl: range 0 to {} is outside 0 to {size}",
                size + 1
            ),
        ),
        (
            3,
            2,
            format!("data file room.jsonl: range 3 to 2 is outside 0 to {size}"),
        ),
        (
            0,
            2,
            "data file room.jsonl: bytes 0 to 2 are not UTF-8".to_string(),
        ),
    ] {
        assert_eq!(
            read(path, "plugin-x", "room.jsonl", from, to).unwrap_err(),
            message
        );
    }
    append(path, "plugin-x", "long.txt", &"y".repeat(1_048_577)).unwrap();
    assert_eq!(
        read(path, "plugin-x", "long.txt", 0, 1_048_577).unwrap_err(),
        "data file long.txt: range 0 to 1048577 is longer than 1048576 bytes"
    );
    assert_eq!(
        read(path, "plugin-x", "long.txt", 1, 1_048_577).unwrap()["text"]
            .as_str()
            .unwrap()
            .len(),
        1_048_576
    );
}

// contract: data-file.remove.removes-the-file
#[test]
fn data_file_remove_removes_the_file() {
    let config = folder::Folder::new();
    let path = config.path();
    remove(path, "plugin-x", "room.jsonl").unwrap();
    append(path, "plugin-x", "room.jsonl", "line\n").unwrap();
    remove(path, "plugin-x", "room.jsonl").unwrap();
    assert!(!path.join("plugin-data/plugin-x/files/room.jsonl").exists());
    assert_eq!(
        read(path, "plugin-x", "room.jsonl", 0, 0).unwrap()["size"],
        0
    );
    assert_eq!(
        append(path, "plugin-x", "room.jsonl", "again\n").unwrap()["offset"],
        0
    );
}

// contract: data-file.name.refuses-a-path
#[test]
fn data_file_refuses_a_name_and_a_plugin() {
    let config = folder::Folder::new();
    let path = config.path();
    let long = "a".repeat(129);
    for name in ["../x", "a/b", "", ".hidden", "A.txt", long.as_str()] {
        assert_eq!(
            append(path, "plugin-x", name, "x").unwrap_err(),
            format!("data file {name} is not a file name")
        );
        assert_eq!(
            read(path, "plugin-x", name, 0, 0).unwrap_err(),
            format!("data file {name} is not a file name")
        );
        assert_eq!(
            remove(path, "plugin-x", name).unwrap_err(),
            format!("data file {name} is not a file name")
        );
    }
    assert_eq!(
        append(path, "../x", "room.jsonl", "x").unwrap_err(),
        "data file: plugin ../x is not a plugin identifier"
    );
    assert!(
        !path.join("plugin-data").exists(),
        "a refusal made a folder"
    );
    append(path, "plugin-x", &"a".repeat(128), "x").unwrap();
}
