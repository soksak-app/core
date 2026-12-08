//! Checks the judgement of a read-only volume on Windows (docs/spec/cli.md#mcp-registration). A user without administrator rights
//! cannot mount a read-only volume on Windows, so the refusal is checked with the Windows platform whose query of the flags of a
//! volume answers FILE_READ_ONLY_VOLUME for the folder of the test, and the acceptance with the real query of a writable volume.

use std::path::Path;
use std::sync::Arc;

use windows::Win32::System::SystemServices::FILE_READ_ONLY_VOLUME;

use super::Windows;
use crate::platform;
use crate::setup::require_writable_volume;

/// The name of the folder whose volume the query of the test answers as read-only.
const READ_ONLY_FOLDER: &str = "read-only-volume";

/// The flags of the volume of path: FILE_READ_ONLY_VOLUME for a path in a folder named READ_ONLY_FOLDER, and the flags that the
/// system answers for any other path, so the registration changes no other judgement of a test that runs at the same time.
fn marked_read_only(path: &Path) -> Result<u32, String> {
    if path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == READ_ONLY_FOLDER)
    {
        return Ok(FILE_READ_ONLY_VOLUME);
    }
    super::process::volume_flags(path)
}

/// Ends the registration of the platform of the test.
struct Registered;

impl Drop for Registered {
    fn drop(&mut self) {
        platform::register(None);
    }
}

// A sok on a volume whose flags hold FILE_READ_ONLY_VOLUME is refused with the text of every system, and a sok on the writable
// volume of the temporary folder is accepted through the real query of the system.
// contract: cli.setup.refuses-a-read-only-volume
#[test]
fn refuses_a_sok_on_a_read_only_volume() {
    let root = tempfile::tempdir().expect("temporary folder");
    let folder = root.path().join(READ_ONLY_FOLDER);
    std::fs::create_dir(&folder).expect("the folder of the read-only volume");
    let read_only = folder.join("sok.exe");
    std::fs::write(&read_only, "").expect("sok");
    let writable = root.path().join("sok.exe");
    std::fs::write(&writable, "").expect("sok");
    {
        platform::register(Some(Arc::new(Windows {
            volume_flags: marked_read_only,
        })));
        let _registered = Registered;
        assert_eq!(
            require_writable_volume(&read_only),
            Err(format!(
                "{} is on a read-only volume; move the application to a folder such as /Applications and start it again",
                read_only.display()
            ))
        );
        assert_eq!(require_writable_volume(&writable), Ok(()));
    }
    assert_eq!(require_writable_volume(&writable), Ok(()));
}
