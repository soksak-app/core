use super::secret::{delete_secret, get_secret, set_secret};

// A test writes one generic password under a service that no application uses, and removes it before the test ends.
// The service name is unique to the process and to the time of the test, so a run never reads or changes a stored secret.
struct Item {
    service: String,
    account: String,
}

impl Drop for Item {
    fn drop(&mut self) {
        if let Err(error) = delete_secret(&self.service, &self.account) {
            eprintln!(
                "the test item of account {} was not removed: {error}",
                self.account
            );
        }
    }
}

// contract: settings.secret.keychain-item
#[test]
fn a_generic_password_is_written_read_overwritten_and_removed() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let item = Item {
        service: format!(
            "app.soksak.plugin-secret.test-{}-{nanos}",
            std::process::id()
        ),
        account: "test-plugin/token".to_string(),
    };
    let (service, account) = (item.service.as_str(), item.account.as_str());

    assert_eq!(
        get_secret(service, account),
        Ok(None),
        "no item before the write"
    );

    let first = [0xff, 0x00, b'a'];
    assert_eq!(set_secret(service, account, &first), Ok(()));
    assert_eq!(
        get_secret(service, account),
        Ok(Some(first.to_vec())),
        "the bytes are read back unchanged"
    );

    assert_eq!(set_secret(service, account, b"second"), Ok(()));
    assert_eq!(
        get_secret(service, account),
        Ok(Some(b"second".to_vec())),
        "a write replaces the value"
    );

    assert_eq!(delete_secret(service, account), Ok(()));
    assert_eq!(
        get_secret(service, account),
        Ok(None),
        "no item after the delete"
    );
    assert_eq!(
        delete_secret(service, account),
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
