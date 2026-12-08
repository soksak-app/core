//! The secret store of Windows: one generic credential of the Credential Manager of the current user for each service and account
//! (docs/spec/settings.md#secret-settings). The credential has the target name `<service>/<account>`, the user name of the account
//! and the persistence of the local machine, and its blob holds the bytes of the value, so it belongs to the user, stays across
//! logons, roams to no other computer, and the system encrypts it under the logon of the user, as an item of the login keychain of
//! macOS is. The calls run on the calling thread and start no subprocess.

use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
    CredReadW, CredWriteW,
};
use windows::core::{PCWSTR, PWSTR};

/// CRED_MAX_CREDENTIAL_BLOB_SIZE, the bytes that the blob of a credential holds at most.
const MAX_BLOB_SIZE: usize = 5 * 512;

/// A NUL-terminated wide text, or None when the text holds a NUL, which the system would read as its end.
fn wide(text: &str) -> Option<Vec<u16>> {
    (!text.contains('\0')).then(|| text.encode_utf16().chain(Some(0)).collect())
}

/// The target name of the credential of service and account and the account, as NUL-terminated wide texts.
fn target(service: &str, account: &str) -> Result<(Vec<u16>, Vec<u16>), String> {
    let target = wide(&format!("{service}/{account}")).ok_or_else(|| {
        format!("secret service {service:?} and account {account:?}: invalid argument")
    })?;
    let user =
        wide(account).ok_or_else(|| format!("secret account {account:?}: invalid argument"))?;
    Ok((target, user))
}

/// The error of a call of the credentials of account, with the message of the system.
fn failure(account: &str, error: &windows::core::Error) -> String {
    format!("secret account {account}: {}", error.message())
}

/// Writes value as the credential of service and account, replacing an earlier value. A value beyond the blob of a credential is
/// refused and changes nothing.
pub fn set_secret(service: &str, account: &str, value: &[u8]) -> Result<(), String> {
    if value.len() > MAX_BLOB_SIZE {
        return Err(format!(
            "secret value of account {account} is longer than {MAX_BLOB_SIZE} bytes"
        ));
    }
    let (mut target, mut user) = target(service, account)?;
    let mut blob = value.to_vec();
    let credential = CREDENTIALW {
        Flags: CRED_FLAGS(0),
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: if blob.is_empty() {
            std::ptr::null_mut()
        } else {
            blob.as_mut_ptr()
        },
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_mut_ptr()),
        ..Default::default()
    };
    // SAFETY: the texts and the blob live during the call, which copies them.
    unsafe { CredWriteW(&credential, 0) }.map_err(|error| failure(account, &error))
}

/// Returns the value of the credential of service and account, or None when no credential exists.
pub fn get_secret(service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
    let (target, _) = target(service, account)?;
    let mut read: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: the target lives during the call, which writes a credential that CredFree releases.
    match unsafe { CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut read) } {
        Ok(()) => {}
        Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(None),
        Err(error) => return Err(failure(account, &error)),
    }
    // SAFETY: the call succeeded, so read points to a credential whose blob holds CredentialBlobSize bytes.
    let value = unsafe {
        let credential = &*read;
        if credential.CredentialBlobSize == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
            .to_vec()
        }
    };
    // SAFETY: the system allocated the credential, which is not used after this call; CredFree returns nothing.
    unsafe { CredFree(read.cast()) };
    Ok(Some(value))
}

/// Removes the credential of service and account. A missing credential is not an error.
pub fn delete_secret(service: &str, account: &str) -> Result<(), String> {
    let (target, _) = target(service, account)?;
    // SAFETY: the target lives during the call.
    match unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) } {
        Err(error) if error.code() != ERROR_NOT_FOUND.to_hresult() => Err(failure(account, &error)),
        _ => Ok(()),
    }
}
