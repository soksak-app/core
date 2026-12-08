use super::*;

use std::io::Read;

fn registry_folder() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("temporary folder");
    std::fs::create_dir(folder.path().join("plugins")).expect("plugins folder");
    std::fs::write(
        folder.path().join("plugins/probe.json"),
        json!({"versions": [
            {"release": {"url": "https://github.com/o/probe/releases/download/v0.1.0/probe-0.1.0.tgz"}},
            {"release": {"url": "https://github.com/o/probe/releases/download/v0.2.0/probe-0.2.0.tgz"}}
        ]})
        .to_string(),
    )
    .expect("plugin entry");
    folder
}

/// Sends a GET request for the target to the server that SOK_GITHUB_API names and returns the status line and the body.
fn get(target: &str) -> (String, String) {
    let address = std::env::var("SOK_GITHUB_API").expect("SOK_GITHUB_API");
    let host = address.strip_prefix("http://").expect("an http address");
    let mut stream = TcpStream::connect(host).expect("connection");
    write!(stream, "GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n").expect("request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("response");
    let (head, body) = response.split_once("\r\n\r\n").expect("a head and a body");
    (
        head.lines().next().expect("status line").to_string(),
        body.to_string(),
    )
}

// The names of the release files are the last segments of the release URLs of every version of every plugin of the folder.
// contract: cli.release-server.release-files-are-the-url-segments
#[test]
fn the_release_files_are_the_last_segments_of_the_release_urls() {
    let folder = registry_folder();
    assert_eq!(
        plugin_names(folder.path()).expect("names"),
        BTreeSet::from(["probe-0.1.0.tgz".to_string(), "probe-0.2.0.tgz".to_string()])
    );
    std::fs::write(
        folder.path().join("plugins/broken.json"),
        r#"{"versions":[{}]}"#,
    )
    .expect("plugin entry");
    assert_eq!(
        plugin_names(folder.path()).expect_err("a version without a URL"),
        format!(
            "{} has a version without a release URL",
            folder.path().join("plugins").join("broken.json").display()
        )
    );
}

// The server lists one release with the fixture count for each release file of the registered folder of an owner, an empty
// list after the first page, and answers 404 for an owner without a folder.
// contract: cli.release-server.lists-the-release-files-of-an-owner
#[test]
fn the_server_lists_the_release_files_of_a_registered_owner() {
    let folder = registry_folder();
    let owner = register(folder.path());
    let (status, body) = get(&format!(
        "/repos/{owner}/probe/releases?per_page=100&page=1"
    ));
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON body"),
        json!([{"assets": [
            {"name": "probe-0.1.0.tgz", "download_count": FIXTURE_DOWNLOADS},
            {"name": "probe-0.2.0.tgz", "download_count": FIXTURE_DOWNLOADS}
        ]}])
    );
    let (status, body) = get(&format!("/repos/{owner}/probe/releases?page=2"));
    assert_eq!((status.as_str(), body.as_str()), ("HTTP/1.1 200 OK", "[]"));
    let (status, _) = get("/repos/nobody/probe/releases");
    assert_eq!(status, "HTTP/1.1 404 Not Found");
}
