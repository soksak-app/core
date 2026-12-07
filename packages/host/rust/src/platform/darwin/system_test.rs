use super::system::os_version;

// The version of the operating system is the product version that sw_vers prints.
// contract: platform.darwin.os-version-is-the-product-version
#[test]
fn the_os_version_is_the_product_version() {
    let output = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .expect("run sw_vers");
    assert!(
        output.status.success(),
        "sw_vers ended with {}",
        output.status
    );
    let want = String::from_utf8(output.stdout)
        .expect("the output of sw_vers is UTF-8")
        .trim()
        .to_string();
    assert_eq!(
        os_version(),
        Ok(want.clone()),
        "the OS version; sw_vers prints {want:?}"
    );
}
