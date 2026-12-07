//! The Dock menu and the application menu of the macOS module (dock.rs). The library installs and selects their items on the main
//! thread, which a unit test does not run, so the test checks the refusals before the library and the preferred language, which the
//! library reads from the defaults of the person.

use std::process::Command;

use super::dock::{install, menu_select, preferred_language, select};

// A title with a NUL byte is refused before the library, because a C text ends at its first NUL.
// contract: platform.darwin.menu-titles-refuse-a-nul
#[test]
fn a_menu_title_with_a_nul_is_refused() {
    assert_eq!(
        install("New\0Window", Box::new(|| {})),
        Err("new window title contains a NUL byte".into())
    );
    assert_eq!(
        menu_select(1, "File\0", "New Window"),
        Err("menu title contains a NUL byte".into())
    );
    assert_eq!(
        menu_select(1, "File", "New\0Window"),
        Err("menu item title contains a NUL byte".into())
    );
    assert_eq!(
        select("New\0Window"),
        Err("Dock menu item title contains a NUL byte".into())
    );
}

// The preferred language is the primary tag of the first language of the person, in lowercase.
// contract: platform.darwin.dock-and-menu-go-through-the-library
#[test]
fn the_preferred_language_is_the_first_language_of_the_person() {
    let output = Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .expect("defaults runs");
    assert!(
        output.status.success(),
        "defaults read the languages: {output:?}"
    );
    // defaults prints the list as a property list: "(\n    \"ko-KR\",\n    \"en-KR\"\n)".
    let text = String::from_utf8(output.stdout).expect("the languages are UTF-8");
    let first = text
        .lines()
        .map(|line| line.trim().trim_end_matches(',').trim_matches('"'))
        .find(|line| !line.is_empty() && *line != "(" && *line != ")")
        .expect("the person has a language");
    let want = first.split('-').next().expect("a tag").to_lowercase();
    assert_eq!(preferred_language(), Ok(want));
}
