//! The workbench relays a registration of a view while the close of its surface runs, after the close removed the surface: the
//! host knows the surface as removed and discards that relay, and a surface that never had a view is not known as removed, so its
//! relay is still refused (docs/spec/exposure.md#relay).

use super::Documents;

// contract: view.exposure.register
#[test]
fn a_closed_surface_is_known_as_removed_and_an_unknown_surface_is_not() {
    let documents = Documents::default();
    assert!(
        !documents.surface_ended("tab-ended"),
        "a surface is removed before any close"
    );
    documents.end_surface("tab-ended");
    assert!(
        documents.surface_ended("tab-ended"),
        "the close did not mark the surface as removed"
    );
    assert!(
        !documents.surface_ended("tab-unknown"),
        "a surface that never closed is known as removed"
    );
}
