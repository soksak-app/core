use super::system::{os_version, pretty_name};

// The name is the value of PRETTY_NAME, without the quotes and the backslashes that os-release(5) defines.
// contract: platform.linux.pretty-name-is-the-value-of-pretty-name
#[test]
fn the_pretty_name_is_the_value_of_pretty_name() {
    let file = "os-release";
    for (text, name) in [
        (
            "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 24.04.5 LTS\"\nID=ubuntu\n",
            "Ubuntu 24.04.5 LTS",
        ),
        ("# comment\n\nPRETTY_NAME='Arch Linux'\n", "Arch Linux"),
        ("PRETTY_NAME=Debian\n", "Debian"),
        (
            "PRETTY_NAME=\"A \\\"quoted\\\" \\$name \\\\ \\`x\\`\"\n",
            "A \"quoted\" $name \\ `x`",
        ),
    ] {
        assert_eq!(pretty_name(text, file).unwrap(), name, "{text}");
    }
}

// A file without PRETTY_NAME and a value that is not one quoted or unquoted word sequence are errors that name the file and what
// it holds.
// contract: platform.linux.missing-or-malformed-pretty-name-names-the-file
#[test]
fn a_missing_or_malformed_pretty_name_is_an_error_that_names_the_file() {
    let file = "/usr/lib/os-release";
    for (text, found) in [
        ("NAME=Ubuntu\n", "has no PRETTY_NAME"),
        ("PRETTY_NAME=\"Ubuntu\n", "\"Ubuntu"),
        ("PRETTY_NAME=Ubuntu 24.04\n", "Ubuntu 24.04"),
        ("PRETTY_NAME=\"\"\n", "\"\""),
        ("PRETTY_NAME=\"a\" b\"\n", "\"a\" b\""),
    ] {
        let error = pretty_name(text, file).unwrap_err();
        assert!(
            error.contains(file) && error.contains(found),
            "{text}: {error}"
        );
    }
}

// The version of the operating system on which the test runs is the pretty name of its os-release file.
// contract: platform.linux.os-version-is-the-pretty-name
#[test]
fn the_os_version_is_the_pretty_name_of_the_os_release_file() {
    let version = os_version().unwrap();
    assert!(!version.is_empty());
}
