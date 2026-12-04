use std::cell::RefCell;
use std::rc::Rc;

use ::windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, WIN32_ERROR};

use super::{Watch, dark_of_light_theme, is_dark, read_light_theme};

// contract: platform.windows.appearance.apps-light-theme-decides-dark
#[test]
fn the_light_theme_setting_decides_the_dark_flag() {
    assert_eq!(dark_of_light_theme(Ok(0)), Ok(true));
    assert_eq!(dark_of_light_theme(Ok(1)), Ok(false));
    assert_eq!(
        dark_of_light_theme(Err(WIN32_ERROR(ERROR_FILE_NOT_FOUND.0))),
        Ok(false)
    );
    assert_eq!(
        dark_of_light_theme(Ok(2)),
        Err(r"application appearance: AppsUseLightTheme of HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize holds 2, not 0 or 1".to_string())
    );
    let failure = dark_of_light_theme(Err(ERROR_ACCESS_DENIED)).expect_err("a failed read");
    assert!(
        failure.starts_with(r"application appearance: AppsUseLightTheme of HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize: "),
        "{failure}"
    );
}

// contract: platform.windows.appearance.apps-light-theme-decides-dark
#[test]
fn the_application_appearance_reads_the_personalization_of_the_user() {
    let want = dark_of_light_theme(read_light_theme(None)).expect("the setting");
    assert_eq!(is_dark(), Ok(want));
}

// contract: platform.windows.appearance.watch-reports-each-change
#[test]
fn the_appearance_watch_reports_only_a_change_of_the_flag() {
    let reported = Rc::new(RefCell::new(Vec::new()));
    let into = reported.clone();
    let mut watch = Watch {
        dark: false,
        changed: Box::new(move |dark| into.borrow_mut().push(dark)),
    };
    for dark in [false, true, true, false] {
        watch.read(dark);
    }
    assert_eq!(*reported.borrow(), [true, false]);
}

// contract: platform.windows.appearance.watch-reports-each-change
#[test]
fn a_second_appearance_watch_is_refused() {
    super::WATCH.with(|watch| {
        *watch.borrow_mut() = Some(Watch {
            dark: false,
            changed: Box::new(|_| {}),
        })
    });
    assert_eq!(
        super::observe(Box::new(|_| {})),
        Err("the application appearance is already watched".to_string())
    );
}
