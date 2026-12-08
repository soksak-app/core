//! Tests of the socket folder of the local endpoint on macOS and Linux: its private modes, its owner, its kind, the length limit
//! of a socket path and the removal of the sockets of ended processes. Windows has no socket folder: the endpoint is a named
//! pipe, whose name is not a path of the file system (docs/spec/endpoint.md#transport), so these tests run only on Unix.
#![cfg(unix)]

use soksak_host_test_support::endpoint_case::CasePage;
use soksak_host_test_support::folder;
use soksak_host_test_support::platform as endpoint_client;
use soksak_host_test_support::test_system;

use std::path::Path;

use soksak_host::endpoint::Endpoint;

fn mode(path: &Path) -> u32 {
    soksak_host::platform::current()
        .unwrap()
        .file_mode(path)
        .unwrap()
        & 0o777
}

// contract: endpoint.socket.private-modes
#[test]
fn the_socket_folder_and_the_socket_are_private_to_the_user() {
    let config = folder::Folder::new();
    let page = CasePage::without_steps(&["main"]);
    let endpoint = Endpoint::start(
        &config.path().join("sockets"),
        config.path(),
        "test-modes",
        page,
    )
    .unwrap();
    assert_eq!(mode(&config.path().join("sockets")), 0o700);
    assert_eq!(mode(Path::new(endpoint.address())), 0o600);
    endpoint.stop();
}

/// The number of an ended process.
fn ended_process() -> u32 {
    let mut child = std::process::Command::new("/usr/bin/true").spawn().unwrap();
    child.wait().unwrap();
    child.id()
}

// contract: endpoint.socket.sweeps-ended-process-sockets
#[test]
fn sockets_of_ended_processes_are_removed() {
    let config = folder::Folder::new();
    let sockets = config.path().join("sockets");
    test_system::create_dir_with_mode(&sockets, 0o700).unwrap();
    let ended = sockets.join(format!("test-sweep-{}.sock", ended_process()));
    let running = sockets.join(format!(
        "test-sweep-{}.sock",
        test_system::parent_process_id()
    ));
    let other = sockets.join(format!("test-other-{}.sock", ended_process()));
    for path in [&ended, &running, &other] {
        std::fs::write(path, "").unwrap();
    }
    let page = CasePage::without_steps(&["main"]);
    let endpoint = Endpoint::start(&sockets, config.path(), "test-sweep", page).unwrap();
    let found = (ended.exists(), running.exists(), other.exists());
    endpoint.stop();
    assert_eq!(
        found,
        (false, true, true),
        "ended, running, other application"
    );
}

// contract: endpoint.socket.refuses-open-directory
#[test]
fn a_socket_directory_open_to_others_is_refused() {
    let config = folder::Folder::new();
    let sockets = config.path().join("sockets");
    std::fs::create_dir(&sockets).unwrap();
    soksak_host::platform::current()
        .unwrap()
        .set_file_mode(&sockets, 0o755)
        .unwrap();
    let page = CasePage::without_steps(&["main"]);
    let refused = Endpoint::start(&sockets, config.path(), "test-open", page)
        .err()
        .unwrap();
    assert!(refused.contains("mode 755"), "{refused}");
    assert!(!config.path().join("endpoint.json").exists());
}

// contract: endpoint.socket.refuses-foreign-owner
#[test]
fn a_socket_directory_of_another_user_is_refused() {
    // The check looks at the owner before the permissions.
    let config = folder::Folder::new();
    let foreign = endpoint_client::foreign_owner_directory(config.path());
    let page = CasePage::without_steps(&["main"]);
    let refused = Endpoint::start(&foreign, config.path(), "test-owner", page)
        .err()
        .unwrap();
    assert!(refused.contains("belongs to another user"), "{refused}");
}

// contract: endpoint.socket.refuses-non-directory
#[test]
fn a_socket_path_that_is_not_a_directory_is_refused() {
    let config = folder::Folder::new();
    let target = config.path().join("target");
    std::fs::create_dir(&target).unwrap();
    let sockets = config.path().join("sockets");
    test_system::link(&target, &sockets).unwrap();
    let page = CasePage::without_steps(&["main"]);
    let refused = Endpoint::start(&sockets, config.path(), "test-link", page)
        .err()
        .unwrap();
    assert!(refused.contains("is not a directory"), "{refused}");
}

// contract: endpoint.socket.path-over-limit
#[test]
fn a_socket_path_over_the_limit_is_refused() {
    let config = folder::Folder::new();
    let sockets = config.path().join("s".repeat(120));
    let address = sockets.join(format!("test-long-{}.sock", std::process::id()));
    let page = CasePage::without_steps(&["main"]);
    let refused = Endpoint::start(&sockets, config.path(), "test-long", page)
        .err()
        .unwrap();
    assert_eq!(
        refused,
        format!(
            "endpoint socket path {} is {} bytes, over the limit of {} bytes of a unix socket address",
            address.display(),
            address.as_os_str().as_encoded_bytes().len(),
            endpoint_client::socket_path_limit()
        )
    );
}
