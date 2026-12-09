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
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use serde_json::{Value, json};

use crate::routine::spawn_named;

/// The download count that each plugin release file of a fixture registry has.
pub const FIXTURE_DOWNLOADS: u64 = 7;

static FOLDERS: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());
static NEXT_OWNER: AtomicUsize = AtomicUsize::new(0);
static SERVER: OnceLock<()> = OnceLock::new();

/// The registered folders.
fn folders() -> MutexGuard<'static, Vec<(String, PathBuf)>> {
    // default: the list only grows by whole entries, so a panic that poisons its lock leaves every entry readable.
    FOLDERS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Registers the registry folder `dir` and returns the owner name that its plugins name as their repository owner.
pub fn register(dir: &Path) -> String {
    let owner = format!("fixture{}", NEXT_OWNER.fetch_add(1, Ordering::SeqCst));
    folders().push((owner.clone(), dir.to_path_buf()));
    SERVER.get_or_init(start);
    owner
}

fn start() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind the releases server");
    let address = listener
        .local_addr()
        .expect("address of the releases server");
    spawn_named("release server", move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => handle(stream),
                Err(error) => eprintln!("release server: the connection was not accepted: {error}"),
            }
        }
    });
    // SAFETY: the variable is set once, before any registry build of the test binary reads it.
    unsafe { std::env::set_var("SOK_GITHUB_API", format!("http://{address}")) };
}

fn handle(mut stream: TcpStream) {
    let clone = match stream.try_clone() {
        Ok(clone) => clone,
        Err(error) => {
            eprintln!("release server: the connection was not cloned: {error}");
            return;
        }
    };
    let mut reader = BufReader::new(clone);
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(0) => return,
        Ok(_) => {}
        Err(error) => {
            eprintln!("release server: the request line was not read: {error}");
            return;
        }
    }
    loop {
        let mut header = String::new();
        match reader.read_line(&mut header) {
            Ok(0) => break,
            Ok(_) if header == "\r\n" => break,
            Ok(_) => {}
            Err(error) => {
                eprintln!("release server: a header was not read: {error}");
                break;
            }
        }
    }
    let target = line
        .split_whitespace()
        .nth(1)
        // default: a request line without a target names no owner, so the lookup answers 404.
        .unwrap_or_default()
        .to_string();
    // default: a target without a query has no page parameter, so it asks for the first page.
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    // default: a path without an owner segment names no owner, so the lookup answers 404.
    let owner = path.split('/').nth(2).unwrap_or_default();
    let page = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("page="))
        // default: a request without a page parameter asks for the first page.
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

/// The releases list that holds one release with an asset for each plugin release file of the folder of the owner. An owner with no
/// registered folder has no list, and a folder whose plugins cannot be read has none either, which the response reports as 404.
fn releases_of(owner: &str) -> Option<Vec<u8>> {
    let dir = folders()
        .iter()
        .find(|(name, _)| name == owner)
        .map(|(_, dir)| dir.clone())?;
    let names = match plugin_names(&dir) {
        Ok(names) => names,
        Err(error) => {
            eprintln!("release server: {error}");
            return None;
        }
    };
    let assets: Vec<Value> = names
        .iter()
        .map(|name| json!({"name": name, "download_count": FIXTURE_DOWNLOADS}))
        .collect();
    Some(
        crate::json_write::write_json(&json!([{ "assets": assets }]))
            .expect("a JSON value serializes"),
    )
}

/// The last segment of the release URL of each version of each plugin of the registry folder `dir`.
fn plugin_names(dir: &Path) -> Result<BTreeSet<String>, String> {
    let entries = std::fs::read_dir(dir.join("plugins"))
        .map_err(|error| format!("the plugins of {} were not read: {error}", dir.display()))?;
    let mut names = BTreeSet::new();
    for entry in entries {
        let entry = entry
            .map_err(|error| format!("an entry of {} was not read: {error}", dir.display()))?;
        let path = entry.path();
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{} was not read: {error}", path.display()))?;
        let plugin: Value = serde_json::from_str(&text)
            .map_err(|error| format!("{} is not JSON: {error}", path.display()))?;
        let versions = plugin["versions"]
            .as_array()
            .ok_or_else(|| format!("{} has no versions list", path.display()))?;
        for version in versions {
            let url = version["release"]["url"]
                .as_str()
                .ok_or_else(|| format!("{} has a version without a release URL", path.display()))?;
            names.insert(
                url.rsplit_once('/')
                    .map_or(url, |(_, name)| name)
                    .to_string(),
            );
        }
    }
    Ok(names)
}

#[cfg(test)]
#[path = "release_server_test.rs"]
mod tests;
