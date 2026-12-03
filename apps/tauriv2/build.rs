fn main() {
    // The build script runs on the host platform, so the target operating system is read from an environment variable.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // This program links soksak-host, which loads the packages/native shared object at the start of the process. A run path
        // that a build script gives applies only to the targets of its own package, so this package gives the folder of the
        // shared object, which the pkg-config package soksak-linux names (docs/spec/hosts.md#linux-state).
        let library = pkg_config::Config::new()
            .probe("soksak-linux")
            .expect("soksak-linux must be built and listed in PKG_CONFIG_PATH");
        for directory in &library.link_paths {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", directory.display());
        }
    }
    tauri_build::build()
}
