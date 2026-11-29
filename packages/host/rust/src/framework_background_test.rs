//! The Frontend port of the Rust host has set_background(Option<Color>) -> Result<()>. The Rust hosts parse the colour text before the
//! call, so the port takes a parsed colour, while the Go port takes the text and returns an error (framework_background_test.go).

use crate::framework::{Color, Frontend, Result};

// contract: host.frontend-port.set-background-takes-a-color
#[test]
fn frontend_port_has_set_background() {
    // The generic function compiles only while Frontend::set_background takes Option<Color> and returns Result<()>.
    fn port<F: Frontend + ?Sized>(frontend: &F, background: Option<Color>) -> Result<()> {
        frontend.set_background(background)
    }
    assert_ne!(port::<dyn Frontend> as *const () as usize, 0);
}
