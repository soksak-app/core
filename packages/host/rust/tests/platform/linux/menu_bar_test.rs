//! The menu bar of the Linux module (src/platform/linux/menu_bar.rs) against the menu bar of the native library.

use std::rc::Rc;

// A menu of the form of menu_bar.h is set, a menu that the library refuses is an error with the text of the library, and a menu
// with a NUL byte is refused before the library is called.
// contract: platform.linux.menu-bar-answers-the-library
pub fn the_menu_bar_answers_the_library() -> Result<(), String> {
    let menus = r#"[{"title":"File","items":[{"title":"New Window","id":"window.new","key":"cmd+n"},{"separator":true},{"title":"Copy","edit":"copy","key":"cmd+c"}]}]"#;
    soksak_host::platform::set_menu_bar(menus, Rc::new(|_| {}))?;
    let refused =
        r#"[{"title":"File","items":[{"title":"New Window","id":"window.new","key":"hyper+n"}]}]"#;
    match soksak_host::platform::set_menu_bar(refused, Rc::new(|_| {})) {
        Err(error)
            if error
                == r#"menu bar: item 0 of menu 0: the key "hyper+n" has the unknown modifier "hyper""# =>
            {}
        other => return Err(format!("a key with an unknown modifier answered {other:?}")),
    }
    match soksak_host::platform::set_menu_bar("[\0]", Rc::new(|_| {})) {
        Err(error) if error == "the menu contains a NUL byte" => Ok(()),
        other => Err(format!("a menu with a NUL byte answered {other:?}")),
    }
}
