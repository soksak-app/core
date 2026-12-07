use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;

// The reason of a Windows error code is the English (United States) message of the system with a lowercase first letter, as the
// Go sok writes it, also on a system whose user interface language is another one.
// contract: cli.file.errors-name-the-path-and-the-reason
#[test]
fn the_reason_of_a_windows_error_is_the_english_text_of_the_system() {
    let missing = std::io::Error::from_raw_os_error(ERROR_FILE_NOT_FOUND.0 as i32);
    assert_eq!(
        crate::files::os_reason(&missing),
        "the system cannot find the file specified."
    );
}
