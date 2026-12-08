//! The secret store of Windows through the platform: a generic credential of the current user. The service of the test is unique to
//! the process, and the test removes its credential, so the credentials of the person are never read or changed.

use super::super::Platform;
use super::Windows;

/// Removes the credential of the test when the test ends, also after a failed assertion.
struct RemoveCredential<'a> {
    service: &'a str,
    account: &'a str,
}

impl Drop for RemoveCredential<'_> {
    fn drop(&mut self) {
        if let Err(error) = Windows.secret_delete(self.service, self.account) {
            eprintln!("the credential of the test was not removed: {error}");
        }
    }
}

// contract: platform.windows.secret-is-a-generic-credential
#[test]
fn the_secret_credential_is_written_read_overwritten_and_removed() {
    let service = format!("app.soksak.plugin-secret.test-{}", std::process::id());
    let account = "test-plugin/token";
    let _remove = RemoveCredential {
        service: &service,
        account,
    };

    assert_eq!(
        Windows.secret_get(&service, account),
        Ok(None),
        "the read before the write"
    );

    let first = [0xff, 0x00, b'a'];
    assert_eq!(Windows.secret_set(&service, account, &first), Ok(()));
    assert_eq!(
        Windows.secret_get(&service, account),
        Ok(Some(first.to_vec()))
    );

    assert_eq!(Windows.secret_set(&service, account, b"second"), Ok(()));
    assert_eq!(
        Windows.secret_get(&service, account),
        Ok(Some(b"second".to_vec())),
        "the read after the overwrite"
    );

    // A value beyond the blob of a credential is refused and leaves the stored value.
    assert_eq!(
        Windows.secret_set(&service, account, &[b'x'; 2561]),
        Err(format!(
            "secret value of account {account} is longer than 2560 bytes"
        ))
    );
    assert_eq!(
        Windows.secret_get(&service, account),
        Ok(Some(b"second".to_vec())),
        "the read after the refused write"
    );

    assert_eq!(Windows.secret_delete(&service, account), Ok(()));
    assert_eq!(
        Windows.secret_get(&service, account),
        Ok(None),
        "the read after the delete"
    );
    assert_eq!(
        Windows.secret_delete(&service, account),
        Ok(()),
        "the delete of a missing credential"
    );
}
