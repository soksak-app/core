use super::*;

// A build with the dev feature uses the .dev identifier of its application and runs beside the installed application; any
// other build, also a diagnostic release, uses the release identifier and reads the configuration folder of the installed
// application.
// contract: cli.identity.build-identifier
#[test]
fn the_build_identifier_follows_the_dev_feature() {
    let release = if cfg!(feature = "gpuikit") {
        "app.soksak.gpuikit"
    } else {
        "app.soksak.tauri"
    };
    assert_eq!(RELEASE_IDENTIFIER, release);
    if cfg!(feature = "dev") {
        assert_eq!(identity(), format!("{release}.dev"));
    } else {
        assert_eq!(identity(), release);
    }
}
