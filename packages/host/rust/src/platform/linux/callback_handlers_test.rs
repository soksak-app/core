//! The callback tables of the Linux module follow the declaration of the native library: each entry of `SP_HOST_CALLBACKS` and
//! `SP_HOST_DIAGNOSTIC_CALLBACKS` of host_callbacks.h, in its order, so the library calls each function through its own field.

/// The declaration of the callback tables, which the library copies field by field.
const HEADER: &str = include_str!("../../../../../native/include/host_callbacks.h");

/// The entry names of the list macro `list` of the header, in their order: each line `X(<mode>, <result>, <name>, ...)`.
fn declared(list: &str) -> Vec<String> {
    let start = HEADER
        .find(&format!("#define {list}(X)"))
        .unwrap_or_else(|| panic!("host_callbacks.h declares no {list}"));
    HEADER[start..]
        .lines()
        .skip(1)
        .map(str::trim)
        .take_while(|line| line.starts_with("X("))
        .map(|line| {
            line.trim_start_matches("X(")
                .split(',')
                .nth(2)
                .unwrap_or_else(|| panic!("entry without a name: {line}"))
                .trim()
                .to_string()
        })
        .collect()
}

// contract: platform.native.callback-table-follows-the-header
#[test]
fn the_callback_table_has_each_entry_of_the_header_in_its_order() {
    assert_eq!(
        super::callback_handlers::CALLBACK_NAMES,
        declared("SP_HOST_CALLBACKS"),
        "the callback table differs from SP_HOST_CALLBACKS of host_callbacks.h"
    );
    assert_eq!(
        std::mem::size_of::<super::callback_handlers::Callbacks>(),
        super::callback_handlers::CALLBACK_NAMES.len() * std::mem::size_of::<usize>(),
        "the callback table holds a field that is not one function pointer"
    );
}

// contract: platform.native.diagnostic-callback-table-follows-the-header
#[cfg(feature = "diagnostics")]
#[test]
fn the_diagnostic_callback_table_has_each_entry_of_the_header_in_its_order() {
    assert_eq!(
        super::callback_handlers::DIAGNOSTIC_CALLBACK_NAMES,
        declared("SP_HOST_DIAGNOSTIC_CALLBACKS"),
        "the diagnostic callback table differs from SP_HOST_DIAGNOSTIC_CALLBACKS of host_callbacks.h"
    );
}
