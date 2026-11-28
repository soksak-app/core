//! Serves the releases list of the GitHub API from a local HTTP server, so that a registry build reads the download
//! counts of test releases without the network (docs/spec/registry.md#build). The address of the server is set in the
//! environment variable SOK_GITHUB_API for the test binary. Each registry folder is registered under an owner name that
//! its plugins name as the owner of their repository; the server reads the folder on each request and lists one release
//! with the count FIXTURE_DOWNLOADS for each plugin release file of its plugins. The counts are test data.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};

/// The download count that each plugin release file of a fixture registry has.
pub const FIXTURE_DOWNLOADS: u64 = 7;

static FOLDERS: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());
static NEXT_OWNER: AtomicUsize = AtomicUsize::new(0);
static SERVER: OnceLock<()> = OnceLock::new();

/// Registers the registry folder `dir` and returns the owner name that its plugins name as their repository owner.
pub fn register(dir: &Path) -> String {
    let owner = format!("fixture{}", NEXT_OWNER.fetch_add(1, Ordering::SeqCst));
    FOLDERS
        .lock()
        .expect("folders")
        .push((owner.clone(), dir.to_path_buf()));
    SERVER.get_or_init(start);
    owner
}

fn start() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind the releases server");
    let address = listener
        .local_addr()
        .expect("address of the releases server");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            handle(stream);
        }
    });
    // SAFETY: the variable is set once, before any registry build of the test binary reads it.
    unsafe { std::env::set_var("SOK_GITHUB_API", format!("http://{address}")) };
}

fn handle(mut stream: TcpStream) {
    let Ok(clone) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(clone);
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
            break;
        }
    }
    let target = line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_string();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let owner = path.split('/').nth(2).unwrap_or_default();
    let page = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("page="))
        .unwrap_or("1");
    let answer = if page != "1" {
        Some(b"[]".to_vec())
    } else {
        releases_of(owner)
    };
    let (status, body) = match answer {
        Some(body) => ("200 OK", body),
        None => ("404 Not Found", b"{}".to_vec()),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let written = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(&body));
    if let Err(error) = written {
        eprintln!("release server: the response to {path} was not written: {error}");
    }
}

/// The releases list that holds one release with an asset for each plugin release file of the folder of the owner.
fn releases_of(owner: &str) -> Option<Vec<u8>> {
    let dir = FOLDERS
        .lock()
        .expect("folders")
        .iter()
        .find(|(name, _)| name == owner)
        .map(|(_, dir)| dir.clone())?;
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(dir.join("plugins")).ok()? {
        let text = std::fs::read_to_string(entry.ok()?.path()).ok()?;
        let plugin: Value = serde_json::from_str(&text).ok()?;
        for version in plugin["versions"].as_array()? {
            let url = version["release"]["url"].as_str()?;
            names.insert(url.rsplit('/').next()?.to_string());
        }
    }
    let assets: Vec<Value> = names
        .iter()
        .map(|name| json!({"name": name, "download_count": FIXTURE_DOWNLOADS}))
        .collect();
    serde_json::to_vec(&json!([{ "assets": assets }])).ok()
}
