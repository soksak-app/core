//! The macOS keychain holds a secret setting value as one generic password of the service and the account
//! (docs/spec/settings.md#secret-settings). keyring with the apple-native feature writes and reads the item through
//! Security.framework, so no subprocess runs.

use keyring::{Entry, Error};

/// Writes value as the generic password of service and account, replacing an earlier value.
pub fn set_secret(service: &str, account: &str, value: &[u8]) -> Result<(), String> {
    entry(service, account)?
        .set_secret(value)
        .map_err(|error| describe(account, error))
}

/// Returns the value of the generic password of service and account, or None when no item exists.
pub fn get_secret(service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
    match entry(service, account)?.get_secret() {
        Ok(value) => Ok(Some(value)),
        Err(Error::NoEntry) => Ok(None),
        Err(error) => Err(describe(account, error)),
    }
}

/// Removes the generic password of service and account. Removing a missing item succeeds.
pub fn delete_secret(service: &str, account: &str) -> Result<(), String> {
    match entry(service, account)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(error) => Err(describe(account, error)),
    }
}

fn entry(service: &str, account: &str) -> Result<Entry, String> {
    Entry::new(service, account).map_err(|error| describe(account, error))
}

/// Names the account in the error, and never the value, so a keychain error reaches the log without the secret.
fn describe(account: &str, error: Error) -> String {
    format!("keychain account {account}: {error}")
}
