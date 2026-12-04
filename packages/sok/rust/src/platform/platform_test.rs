use super::*;

// The current implementation is the registered one; without a registration it is a new implementation of the operating
// system. The test registers the implementation of the operating system, so a test that runs at the same time and calls current
// uses the same behavior.
// contract: cli.platform.current-is-the-registered-implementation
#[test]
fn the_current_implementation_is_the_registered_one() {
    let registered = native();
    register(Some(registered.clone()));
    let current_registered = current().expect("registered implementation");
    register(None);
    assert!(std::sync::Arc::ptr_eq(&current_registered, &registered));
    let unregistered = current().expect("implementation of the operating system");
    assert!(!std::sync::Arc::ptr_eq(&unregistered, &registered));
    assert_eq!(unregistered.key(), registered.key());
}
