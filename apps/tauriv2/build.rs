fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // The standard library and the crates of the program each name the system libraries that they need, so the linker of
        // Xcode 15 and later sees -lSystem, -lc and -lobjc more than once and warns about each repeat. The repeats are the same
        // library and change nothing in the program, so the warning of the repeat is turned off for the program.
        println!("cargo:rustc-link-arg-bins=-Wl,-no_warn_duplicate_libraries");
    }
    // The build script runs on the host platform, so the target operating system is read from an environment variable.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // This program links soksak-host, which loads the packages/native shared object at the start of the process. A run path
        // that a build script gives applies only to the targets of its own package. The program runs from the application
        // folder, which holds the shared object beside the executable, so its run path is $ORIGIN, the folder of the executable
        // (docs/spec/installation.md#application-forms). The tests run from the build output, so their run path is the folder of
        // the shared object, which the pkg-config package soksak-linux names (docs/spec/hosts.md#linux-state).
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
        let library = pkg_config::Config::new()
            .probe("soksak-linux")
            .expect("soksak-linux must be built and listed in PKG_CONFIG_PATH");
        for directory in &library.link_paths {
            println!(
                "cargo:rustc-link-arg-tests=-Wl,-rpath,{}",
                directory.display()
            );
        }
    }
    // The manifest of the executable on Windows declares Windows 10 and 11 beside the common controls of the default manifest of
    // tauri-build, without which Windows refuses the layered child window of the window buttons (platform/windows/app.manifest).
    let windows = tauri_build::WindowsAttributes::new()
        .app_manifest(include_str!("platform/windows/app.manifest"));
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
    {
        panic!("the build script of tauri-build failed: {error:#}");
    }
}
