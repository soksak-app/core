fn main() {
    // The build script runs on the host platform, so the target operating system is read from an environment variable.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // The packages/native library is found through the pkg-config package soksak-darwin.
        let library = pkg_config::Config::new()
            .statik(true)
            .probe("soksak-darwin")
            .expect("soksak-darwin must be built and listed in PKG_CONFIG_PATH");
        // cargo does not track the static library that it links, so a change of the library must trigger a relink.
        for directory in &library.link_paths {
            println!(
                "cargo:rerun-if-changed={}",
                directory.join("libsoksak-darwin.a").display()
            );
        }
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // The packages/native shared object is found through the pkg-config package soksak-linux, and its folder is the run path
        // of the tests and benchmarks of this package, which load it at their start (docs/spec/hosts.md#linux-state).
        let library = pkg_config::Config::new()
            .probe("soksak-linux")
            .expect("soksak-linux must be built and listed in PKG_CONFIG_PATH");
        for directory in &library.link_paths {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", directory.display());
            println!(
                "cargo:rerun-if-changed={}",
                directory.join("libsoksak-linux.so").display()
            );
        }
    }
    // The host test library of macOS is linked only into the tests that need it (feature host-test). On Linux the tests load the
    // host test library by its soname at run time and link nothing for the feature.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && std::env::var_os("CARGO_FEATURE_HOST_TEST").is_some()
    {
        let library = pkg_config::Config::new()
            .statik(true)
            .probe("soksak-host-test")
            .expect("soksak-host-test must be built: make -C packages/native build-host-test");
        for directory in &library.link_paths {
            println!(
                "cargo:rerun-if-changed={}",
                directory.join("libhost_test.a").display()
            );
        }
    }
}
