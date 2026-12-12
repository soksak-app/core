//! The generic families of CSS on macOS: each takes the family that `genericFonts` of `workbench.json` declares for darwin
//! ([gpuikit component set](../../../../../docs/spec/hosts.md#gpuikit-component-set), F2165). The target holds its test only on
//! macOS.
#![cfg(target_os = "macos")]

use std::collections::HashSet;

use serde_json::Value;
use soksak_workbench_gpuikit::{components::FontStack, declarations::declarations};

fn workbench() -> Value {
    let path = format!("{}/src/workbench.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

/// chosen returns the family and the fallbacks that stack takes over the held families, as texts.
fn chosen(stack: &FontStack, families: &[&str]) -> (String, Vec<String>) {
    let held: HashSet<String> = families.iter().map(|family| family.to_string()).collect();
    let (family, fallbacks) = stack.choose(&held);
    (family.to_string(), fallbacks.fallback_list().to_vec())
}

/// A generic family of CSS takes the family that `genericFonts` of `workbench.json` declares for the platform, the family that WebKit
/// draws for it there, so `ui-monospace` draws the system mono font on macOS as the page workbench does, not the mono family of
/// gpui-base (Menlo). The text system lists no family whose name starts with a dot, so a declared generic family counts as held
/// ([gpuikit component set](../../../../../docs/spec/hosts.md#gpuikit-component-set), F2165).
#[test]
fn a_generic_family_takes_the_family_that_the_spec_declares_for_the_platform() {
    let table = workbench()["genericFonts"]["darwin"].clone();
    let declared = |generic: &str| table[generic].as_str().unwrap().to_string();
    assert_eq!(declared("ui-monospace"), ".AppleSystemUIFontMonospaced");
    let mono = FontStack::read(declarations().token("ui-mono-font")).unwrap();
    assert_eq!(mono.families()[0].to_string(), declared("ui-monospace"));
    assert_eq!(
        chosen(&mono, &["SF Mono", "Menlo"]).0,
        declared("ui-monospace")
    );
    for generic in ["monospace", "system-ui", "sans-serif", "ui-serif", "serif"] {
        let stack = FontStack::read(generic).unwrap();
        assert_eq!(stack.families()[0].to_string(), declared(generic), "{generic}");
    }
}
