use super::*;

use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, UNPROTECTED_DACL_SECURITY_INFORMATION,
};
use windows::core::{BOOL, PCWSTR, PWSTR};

fn wide_text(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// The owner and the access list of the file or directory at path in SDDL.
fn access_of(path: &Path) -> String {
    let name = wide_path(path);
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            None,
            None,
            None,
            None,
            &mut descriptor,
        )
    }
    .ok()
    .unwrap();
    let mut text = PWSTR::null();
    unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut text,
            None,
        )
    }
    .unwrap();
    let sddl = unsafe { text.to_string() }.unwrap();
    unsafe {
        assert!(LocalFree(Some(HLOCAL(text.0.cast()))).0.is_null());
        assert!(LocalFree(Some(HLOCAL(descriptor.0))).0.is_null());
    }
    sddl
}

/// The SID of the user of the test process in SDDL.
fn user_sid() -> String {
    User::current().unwrap().text().unwrap()
}

fn private_directory_sddl() -> String {
    format!("O:{0}D:P(A;OICI;FA;;;{0})", user_sid())
}

fn private_file_sddl() -> String {
    format!("O:{0}D:P(A;;FA;;;{0})", user_sid())
}

/// Replaces the access list of path with an unprotected list that also allows everyone to read, as a file that another
/// program made, and returns the result in SDDL.
fn share_with_everyone(path: &Path) -> String {
    let sddl = wide_text(&format!("D:(A;;FA;;;{})(A;;FR;;;WD)", user_sid()));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl.as_ptr()),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
    }
    .unwrap();
    let (mut present, mut defaulted) = (BOOL::default(), BOOL::default());
    let mut dacl = std::ptr::null_mut();
    unsafe { GetSecurityDescriptorDacl(descriptor, &mut present, &mut dacl, &mut defaulted) }
        .unwrap();
    let name = wide_path(path);
    unsafe {
        SetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | UNPROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(dacl),
            None,
        )
    }
    .ok()
    .unwrap();
    unsafe { assert!(LocalFree(Some(HLOCAL(descriptor.0))).0.is_null()) };
    access_of(path)
}

// contract: platform.windows.private.protected-list-of-the-current-user
#[test]
fn new_private_directories_have_the_protected_list_of_the_current_user() {
    let root = tempfile::tempdir().unwrap();
    let existing = share_with_everyone(root.path());
    let middle = root.path().join("middle");
    let leaf = middle.join("leaf");
    create_private_directories(&leaf).unwrap();
    for path in [&middle, &leaf] {
        assert_eq!(
            access_of(path),
            private_directory_sddl(),
            "{}",
            path.display()
        );
    }
    create_private_directories(root.path()).unwrap();
    assert_eq!(access_of(root.path()), existing, "the existing directory");
    let file = root.path().join("file");
    std::fs::write(&file, b"").unwrap();
    assert!(
        create_private_directories(&file.join("below")).is_err(),
        "a directory below a file was created"
    );
}

// contract: platform.windows.private.protected-list-of-the-current-user
#[test]
fn new_private_files_have_the_protected_list_of_the_current_user() {
    let directory = tempfile::tempdir().unwrap();

    let created = directory.path().join("process.lock");
    create_private_file(&created)
        .unwrap()
        .write_all(b"owner")
        .unwrap();
    assert_eq!(access_of(&created), private_file_sddl());
    let error = create_private_file(&created).err().unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists, "{error}");

    let mut opened = open_private_file(&created).unwrap();
    let mut contents = String::new();
    opened.read_to_string(&mut contents).unwrap();
    assert_eq!(contents, "owner");
    opened.write_all(b"+").unwrap();
    drop(opened);
    let error = open_private_file(&directory.path().join("missing"))
        .err()
        .unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{error}");

    let appended = directory.path().join("private.log");
    for line in ["first\n", "second\n"] {
        append_private_file(&appended)
            .unwrap()
            .write_all(line.as_bytes())
            .unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&appended).unwrap(),
        "first\nsecond\n"
    );
    assert_eq!(access_of(&appended), private_file_sddl());

    let written = directory.path().join("private.json");
    for contents in ["first contents\n", "second\n"] {
        write_private_file(&written, contents.as_bytes()).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&written).unwrap(), "second\n");
    assert_eq!(access_of(&written), private_file_sddl());
}

// contract: platform.windows.private.existing-file-keeps-its-access
#[test]
fn existing_files_keep_their_access() {
    let directory = tempfile::tempdir().unwrap();
    type Open = fn(&Path) -> Result<(), String>;
    let opens: [(&str, Open); 3] = [
        ("append", |path| {
            append_private_file(path)?
                .write_all(b"+")
                .map_err(|error| error.to_string())
        }),
        ("write", |path| write_private_file(path, b"+")),
        ("open", |path| {
            open_private_file(path)
                .map(drop)
                .map_err(|error| error.to_string())
        }),
    ];
    for (name, open) in opens {
        let path = directory.path().join(name);
        std::fs::write(&path, b"shared").unwrap();
        let existing = share_with_everyone(&path);
        open(&path).unwrap();
        assert_eq!(access_of(&path), existing, "{name}");
    }
}

// contract: platform.windows.private.existing-file-keeps-its-access
#[test]
fn an_open_private_file_can_be_read_and_removed_by_other_opens() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("process.lock");
    let mut file = create_private_file(&path).unwrap();
    file.write_all(b"owner").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "owner");
    std::fs::remove_file(&path).unwrap();
}

// contract: platform.windows.private.reader-refuses-another-user
#[cfg(feature = "diagnostics")]
#[test]
fn private_directory_checks_the_kind_the_owner_and_the_access() {
    let root = tempfile::tempdir().unwrap();
    let parent = root.path().join("parent");
    let created = parent.join("recordings");
    private_directory(&created).unwrap();
    for path in [&parent, &created] {
        assert_eq!(
            access_of(path),
            private_directory_sddl(),
            "{}",
            path.display()
        );
    }
    private_directory(&created).unwrap();

    let file = root.path().join("file");
    std::fs::write(&file, b"").unwrap();
    assert_eq!(
        private_directory(&file),
        Err(format!("{} is not a directory", file.display()))
    );

    let shared = root.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    share_with_everyone(&shared);
    assert_eq!(
        private_directory(&shared),
        Err(format!(
            "{} grants access to S-1-1-0, want the current user alone",
            shared.display()
        ))
    );
}

// contract: platform.windows.private.reader-refuses-another-user
#[test]
fn the_access_check_refuses_another_owner_and_another_user() {
    let user = User::current().unwrap();
    let sid = user.text().unwrap();
    for (sddl, want) in [
        (format!("O:{sid}D:P(A;OICI;FA;;;{sid})"), None),
        (format!("O:{sid}D:P(D;;FW;;;WD)(A;;FA;;;{sid})"), None),
        (
            format!("O:SYD:P(A;;FA;;;{sid})"),
            Some("folder belongs to another user"),
        ),
        (
            format!("O:{sid}D:P(A;;FA;;;{sid})(A;;FR;;;BA)"),
            Some("folder grants access to S-1-5-32-544, want the current user alone"),
        ),
        (
            format!("O:{sid}D:NO_ACCESS_CONTROL"),
            Some("folder grants access to everyone, want the current user alone"),
        ),
    ] {
        let checked = with_descriptor(&sddl, |descriptor| {
            Ok(check_private_access(
                Path::new("folder"),
                descriptor,
                user.sid(),
            ))
        })
        .unwrap();
        assert_eq!(
            checked,
            want.map_or(Ok(()), |text| Err(text.to_string())),
            "{sddl}"
        );
    }
}

// contract: platform.windows.private.protected-list-of-the-current-user
#[test]
fn secure_service_directory_leaves_the_current_user_alone() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("service");
    std::fs::create_dir(&directory).unwrap();
    share_with_everyone(&directory);
    secure_service_directory(&directory).unwrap();
    // SetNamedSecurityInfoW marks the list as passed on to the contents (AI); the owner stays as it was.
    let access = access_of(&directory);
    let want = format!("D:PAI(A;OICI;FA;;;{})", user_sid());
    assert!(
        access.ends_with(&want),
        "{access}, want the access list {want}"
    );
    assert!(secure_service_directory(&directory.join("missing")).is_err());
}

// contract: platform.windows.private.protected-list-of-the-current-user
#[test]
fn is_named_file_follows_the_path() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("process.lock");
    let file = create_private_file(&path).unwrap();
    assert_eq!(is_named_file(&file, &path), Ok(true));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(is_named_file(&file, &path), Ok(false));
    std::fs::write(&path, b"").unwrap();
    assert_eq!(is_named_file(&file, &path), Ok(false));
}

// contract: platform.windows.lock.one-byte-beyond-the-content
#[test]
fn the_file_lock_excludes_other_opens_and_leaves_the_content_readable() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("process.lock");
    let mut owner = create_private_file(&path).unwrap();
    assert!(try_lock_file(&owner).unwrap(), "the first lock");
    owner.write_all(br#"{"pid":1,"boot":"b"}"#).unwrap();
    let starter = open_private_file(&path).unwrap();
    assert!(
        !try_lock_file(&starter).unwrap(),
        "a second open took the held lock"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        r#"{"pid":1,"boot":"b"}"#
    );
    drop(owner);
    assert!(
        try_lock_file(&starter).unwrap(),
        "the lock was not released at the close"
    );
}

// contract: sidecars.environment.windows-writes-no-sok-link
#[test]
fn the_sok_link_writes_nothing_on_windows() {
    use super::super::super::Platform;
    use super::super::Windows;
    let configuration = tempfile::tempdir().unwrap();
    let link = configuration.path().join("sok");
    let target = configuration.path().join("bundle").join("sok");
    assert_eq!(Windows.link_sok(&link, &target), Ok(()));
    let left: Vec<_> = std::fs::read_dir(configuration.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(
        left.is_empty(),
        "the sok link left {left:?} in the configuration directory"
    );
}

// The index of a file is its file index in its volume, which a hard link of the file shares, and a new file at the path has another.
// contract: diagnostics.crash.file-index-is-the-number-of-the-file
#[test]
fn the_index_of_a_file_is_its_file_index() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("report");
    std::fs::write(&path, b"one").unwrap();
    // A second name keeps the file of the first in use, so the file written after the removal gets another index.
    let kept_directory = tempfile::tempdir().unwrap();
    let kept = kept_directory.path().join("kept");
    std::fs::hard_link(&path, &kept).unwrap();
    let index = |path: &Path| {
        let metadata = std::fs::metadata(path).unwrap();
        file_index(path, &metadata).unwrap()
    };
    let first = index(&path);
    assert_eq!(
        index(&kept),
        first,
        "the index of {} is not the index of its other name {}",
        kept.display(),
        path.display()
    );
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, b"two").unwrap();
    assert_ne!(
        index(&path),
        first,
        "a new file at {} has the index of the removed one",
        path.display()
    );
}
