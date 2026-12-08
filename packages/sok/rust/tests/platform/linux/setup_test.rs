//! Checks the setup operations of sok that Linux decides (docs/spec/cli.md#user-path-registration,
//! docs/spec/cli.md#mcp-registration): the setup record of the user PATH registration is in the user configuration folder of the
//! XDG Base Directory Specification of the login shell, and a sok on a read-only volume is refused.

#![cfg(target_os = "linux")]

#[path = "../../support/agents.rs"]
mod agents;
#[path = "../../support/folder.rs"]
mod folder;
#[path = "../../support/signal_end.rs"]
mod signal_end;
#[path = "../../support/platform/system.rs"]
mod system;

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

use agents::Machine;
use folder::Folder;
use soksak_sok::setup::{Environment, configure_user_path, require_writable_volume};

/// Names the folder on which the child process of `refuses_a_sok_on_a_read_only_volume` mounts its read-only volume.
const READ_ONLY_VOLUME_CHILD: &str = "SOKSAK_READ_ONLY_VOLUME_CHILD";

// contract: cli.setup.user-path-registration
#[test]
fn the_setup_record_is_in_the_xdg_configuration_folder() {
    // Each case is the XDG_CONFIG_HOME of the login shell, absolute when it names a folder of the home, and the folder of the home
    // that holds the record.
    for (xdg, absolute, folder) in [
        (None, false, ".config"),
        (Some("relative"), false, ".config"),
        (Some("xdg"), true, "xdg"),
    ] {
        let machine = Machine::new("user-path-record");
        let sok = machine.sok_in(&machine.home.join("Applications/Test.app/Contents/MacOS"));
        let mut environment = Environment {
            home: Some(machine.home_text()),
            path: Some("/usr/bin:/bin".to_string()),
            claude_config_dir: None,
            variables: Default::default(),
        };
        if let Some(xdg) = xdg {
            let value = if absolute {
                machine.home.join(xdg).display().to_string()
            } else {
                xdg.to_string()
            };
            environment
                .variables
                .insert("XDG_CONFIG_HOME".to_string(), value);
        }
        assert!(
            configure_user_path(&environment, "/bin/zsh", &sok, None).expect("register"),
            "XDG_CONFIG_HOME {xdg:?}"
        );
        let record = machine
            .home
            .join(folder)
            .join("app.soksak/agent-setup.json");
        let mode = std::fs::metadata(&record)
            .unwrap_or_else(|error| {
                panic!("XDG_CONFIG_HOME {xdg:?}: {}: {error}", record.display())
            })
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{}", record.display());
        assert!(
            !machine.home.join("Library").exists(),
            "XDG_CONFIG_HOME {xdg:?}: a Library folder was created"
        );
    }
}

// The judgement with which `sok mcp install` refuses the registered sok. Linux has no read-only volume on every system, so the test
// builds one: a child process of the test runs in its own user and mount namespace, mounts a tmpfs on a folder of the test, writes
// the sok, remounts the tmpfs read-only, which statvfs reports as RDONLY, and prints the judgement. The mount ends with the
// namespace when the child exits. The volume of the temporary folder of the test is accepted. The test needs a user namespace that
// a process without privilege may create, and the display run of the Linux test targets names each setting of the kernel that
// refuses it before the test runs (docs/spec/verification.md#user-namespaces).
// contract: cli.setup.refuses-a-read-only-volume
#[test]
fn refuses_a_sok_on_a_read_only_volume() {
    if let Some(folder) = std::env::var_os(READ_ONLY_VOLUME_CHILD) {
        judge_on_a_read_only_volume(Path::new(&folder));
        return;
    }
    let root = Folder::new("read-only");
    let folder = root.path().join("volume");
    std::fs::create_dir(&folder).expect("volume folder");
    // The child writes its own identity maps: after the unshare it holds every capability of the new user namespace, and a process
    // may map its own user and group. The texts are made before the fork, so the child only makes system calls.
    let maps = [
        (c"/proc/self/setgroups", CString::new("deny").expect("text")),
        (
            c"/proc/self/uid_map",
            CString::new(format!("0 {} 1", unsafe { libc::getuid() })).expect("text"),
        ),
        (
            c"/proc/self/gid_map",
            CString::new(format!("0 {} 1", unsafe { libc::getgid() })).expect("text"),
        ),
    ];
    let mut child = Command::new(std::env::current_exe().expect("test executable"));
    child
        .args([
            "--exact",
            "refuses_a_sok_on_a_read_only_volume",
            "--nocapture",
        ])
        .env(READ_ONLY_VOLUME_CHILD, &folder);
    unsafe {
        child.pre_exec(move || {
            if libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNS) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            for (file, text) in &maps {
                let descriptor = libc::open(file.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC);
                if descriptor < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                let length = text.as_bytes().len();
                let written = libc::write(descriptor, text.as_ptr().cast(), length);
                let error = std::io::Error::last_os_error();
                libc::close(descriptor);
                if written != length as isize {
                    return Err(error);
                }
            }
            Ok(())
        });
    }
    let output = child
        .output()
        .expect("run the child in a user and mount namespace");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let want = format!(
        "judgement: {} is on a read-only volume; move the application to a folder such as /Applications and start it again\n",
        folder.join("sok").display()
    );
    assert!(
        output.status.success() && text.contains(&want),
        "read-only volume: {}: {text}",
        output.status
    );
    let writable = root.path().join("sok");
    std::fs::write(&writable, "").expect("sok");
    assert_eq!(require_writable_volume(&writable), Ok(()));
}

/// Mounts a tmpfs on the folder, writes the sok, remounts the tmpfs read-only and prints the judgement of the sok.
fn judge_on_a_read_only_volume(folder: &Path) {
    let target = CString::new(folder.as_os_str().as_bytes()).expect("folder");
    let mounted = unsafe {
        libc::mount(
            c"sok".as_ptr(),
            target.as_ptr(),
            c"tmpfs".as_ptr(),
            0,
            c"mode=0755".as_ptr().cast(),
        )
    };
    assert_eq!(
        mounted,
        0,
        "mount tmpfs on {}: {}",
        folder.display(),
        std::io::Error::last_os_error()
    );
    let sok = folder.join("sok");
    std::fs::write(&sok, "").expect("sok");
    let remounted = unsafe {
        libc::mount(
            std::ptr::null(),
            target.as_ptr(),
            std::ptr::null(),
            libc::MS_REMOUNT | libc::MS_RDONLY,
            std::ptr::null(),
        )
    };
    assert_eq!(
        remounted,
        0,
        "remount {} read-only: {}",
        folder.display(),
        std::io::Error::last_os_error()
    );
    let error =
        require_writable_volume(&sok).expect_err("a sok on a read-only volume was accepted");
    println!("judgement: {error}");
}
