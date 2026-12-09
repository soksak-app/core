//! The secret store of Linux through the platform: an item of the Secret Service of the session bus. The test starts a private
//! session bus and gnome-keyring-daemon on it, whose login keyring the daemon creates and unlocks with a password of the test, so
//! the store of the person is never read or changed. GLib reads the address of the session bus from the environment of the process
//! at its first connection, so the test runs itself again in a child process of the test binary, which receives the address in
//! its environment and runs the store, and the test process changes no environment of its own.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};

use super::super::Platform;
use super::Linux;

/// The variable that names the address of the private session bus to the child process.
const CHILD_BUS: &str = "SOKSAK_SECRET_TEST_BUS";

/// A private session bus with gnome-keyring-daemon on it. Drop ends both processes, waits for them and removes their folder.
struct SecretService {
    folder: tempfile::TempDir,
    bus: Child,
    keyring: Option<Child>,
    address: String,
}

impl SecretService {
    fn start() -> Result<Self, String> {
        let folder = tempfile::Builder::new()
            .prefix("secret-test-")
            .tempdir()
            .map_err(|e| format!("the folder of the test bus cannot be created: {e}"))?;
        let configuration = folder.path().join("session.conf");
        std::fs::write(
            &configuration,
            format!(
                "<busconfig><type>session</type><listen>unix:dir={}</listen><policy context=\"default\">\
                 <allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/><allow own=\"*\"/></policy>\
                 </busconfig>",
                folder.path().display()
            ),
        )
        .map_err(|e| format!("the configuration of dbus-daemon cannot be written: {e}"))?;
        let mut bus = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", configuration.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("dbus-daemon cannot start: {e}"))?;
        let mut address = String::new();
        let read = bus
            .stdout
            .take()
            .map(|output| BufReader::new(output).read_line(&mut address));
        let mut service = SecretService {
            folder,
            bus,
            keyring: None,
            address: address.trim().to_string(),
        };
        match read {
            Some(Ok(count)) if count > 0 => {}
            other => return Err(format!("dbus-daemon gave no address: {other:?}")),
        }
        let (data, runtime) = (
            service.folder.path().join("data"),
            service.folder.path().join("runtime"),
        );
        for folder in [&data, &runtime] {
            std::fs::create_dir(folder)
                .map_err(|e| format!("{} cannot be created: {e}", folder.display()))?;
        }
        // --unlock reads the password of the login keyring from the standard input and creates the keyring when it does not
        // exist, so the login keyring is the unlocked default collection and a write asks the person for nothing.
        let mut keyring = Command::new("gnome-keyring-daemon")
            .args(["--foreground", "--components=secrets", "--unlock"])
            .env("XDG_DATA_HOME", &data)
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("DBUS_SESSION_BUS_ADDRESS", &service.address)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| {
                format!("gnome-keyring-daemon, the Secret Service of the test, cannot start: {e}")
            })?;
        let written = keyring
            .stdin
            .take()
            .map(|mut input| input.write_all(b"check"));
        service.keyring = Some(keyring);
        match written {
            Some(Ok(())) => {}
            other => {
                return Err(format!(
                    "the password of the login keyring cannot be written: {other:?}"
                ));
            }
        }
        // gdbus wait returns when the name has an owner: the bus announces the owner, so the wait follows that event.
        let owned = Command::new("gdbus")
            .args([
                "wait",
                "--session",
                "--timeout",
                "60",
                "org.freedesktop.secrets",
            ])
            .env("DBUS_SESSION_BUS_ADDRESS", &service.address)
            .status()
            .map_err(|e| format!("gdbus cannot wait for org.freedesktop.secrets: {e}"))?;
        if !owned.success() {
            return Err(format!(
                "gnome-keyring-daemon does not own org.freedesktop.secrets: gdbus wait ended with {owned}"
            ));
        }
        Ok(service)
    }
}

/// Ends a child process with SIGTERM and waits for its exit.
fn end(child: &mut Child, name: &str) {
    let pid = libc::pid_t::try_from(child.id()).expect("a process identifier fits pid_t");
    // SAFETY: kill(2) only sends a signal to the child, which has not been waited for, so the identifier names it.
    if unsafe { libc::kill(pid, libc::SIGTERM) } != 0 {
        panic!(
            "{name} cannot be ended: {}",
            std::io::Error::last_os_error()
        );
    }
    if let Err(error) = child.wait() {
        panic!("the test cannot wait for {name}: {error}");
    }
}

impl Drop for SecretService {
    fn drop(&mut self) {
        if let Some(keyring) = self.keyring.as_mut() {
            end(keyring, "gnome-keyring-daemon");
        }
        end(&mut self.bus, "dbus-daemon");
    }
}

// contract: platform.linux.secret-is-an-item-of-the-secret-service
#[test]
fn a_secret_is_written_read_overwritten_and_removed() {
    if let Ok(address) = std::env::var(CHILD_BUS) {
        store_holds_a_secret_on_the_bus_of_the_test(&address);
        return;
    }
    let service = SecretService::start().unwrap_or_else(|error| panic!("{error}"));
    let test = format!(
        "{}::a_secret_is_written_read_overwritten_and_removed",
        module_path!()
            .split_once("::")
            .expect("the module path names the crate")
            .1
    );
    let status = Command::new(std::env::current_exe().expect("the test binary has a path"))
        .args([test.as_str(), "--exact", "--nocapture"])
        .env("DBUS_SESSION_BUS_ADDRESS", &service.address)
        .env(CHILD_BUS, &service.address)
        .status()
        .expect("the test binary starts its child");
    assert!(
        status.success(),
        "the store on the bus of the test failed: {status}"
    );
}

/// The body that the child process runs: it writes, reads, overwrites and removes an item through the store of the platform.
fn store_holds_a_secret_on_the_bus_of_the_test(address: &str) {
    assert_eq!(
        std::env::var("DBUS_SESSION_BUS_ADDRESS").as_deref(),
        Ok(address),
        "the child connects to the bus of the test"
    );
    let (service, account) = (
        format!("app.soksak.plugin-secret.test-{}", std::process::id()),
        "test-plugin/token",
    );
    let platform = Linux;

    assert_eq!(
        platform.secret_get(&service, account),
        Ok(None),
        "no item before the write"
    );

    let first = [0xff, 0x00, b'a'];
    assert_eq!(platform.secret_set(&service, account, &first), Ok(()));
    assert_eq!(
        platform.secret_get(&service, account),
        Ok(Some(first.to_vec())),
        "the bytes are read back unchanged"
    );

    assert_eq!(platform.secret_set(&service, account, b"second"), Ok(()));
    assert_eq!(
        platform.secret_get(&service, account),
        Ok(Some(b"second".to_vec())),
        "a write replaces the value"
    );

    assert_eq!(platform.secret_delete(&service, account), Ok(()));
    assert_eq!(
        platform.secret_get(&service, account),
        Ok(None),
        "no item after the delete"
    );
    assert_eq!(
        platform.secret_delete(&service, account),
        Ok(()),
        "a delete of a missing item succeeds"
    );
}

// The hashed string is the canonical path, with symbolic links resolved, and a default directory reached through a
// symbolic link is the default directory (docs/spec/settings.md#secret-settings).
// contract: settings.secret.host-calls
#[cfg(unix)]
#[test]
fn the_secret_service_compares_and_hashes_the_canonical_path() {
    use sha2::{Digest, Sha256};
    use std::path::Path;
    let real = tempfile::tempdir().expect("temporary directory");
    let links = tempfile::tempdir().expect("temporary directory");
    let link = links.path().join("link");
    std::os::unix::fs::symlink(real.path(), &link).expect("symbolic link");
    let canonical = dunce::canonicalize(real.path()).expect("canonical path");
    assert_eq!(
        crate::secret::service_of(&canonical, Some(&link)),
        crate::secret::PLAIN_SECRET_SERVICE
    );
    let digest = Sha256::digest(canonical.to_string_lossy().as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(
        crate::secret::service_of(&link, Some(Path::new("/srv/soksak/default"))),
        format!("{}.{}", crate::secret::PLAIN_SECRET_SERVICE, &hex[..12])
    );
}
