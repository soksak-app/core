use super::*;

// contract: platform.windows.webview.identity-is-the-controller
#[test]
fn the_identity_of_a_web_view_is_its_controller() {
    let mut controller = 0u8;
    let view = PlatformWebview {
        webview: std::ptr::null_mut(),
        controller: (&raw mut controller).cast(),
        window: std::ptr::null_mut(),
    };
    assert_eq!(id(&view), Ok(view.controller as Handle));
}

// contract: platform.windows.webview.identity-is-the-controller
#[test]
fn a_web_view_without_a_controller_has_no_identity() {
    let view = PlatformWebview {
        webview: std::ptr::null_mut(),
        controller: std::ptr::null_mut(),
        window: std::ptr::null_mut(),
    };
    assert_eq!(
        id(&view),
        Err("webview identity: the web view has no controller".to_string())
    );
}
