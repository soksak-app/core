//! The fixtures of the setup checks (docs/spec/cli.md#agents-in-the-application): the program of the external commands that the
//! setup operations run, and the user variables of the system, which the checks keep apart from the variables of the person. The
//! sok of the workspace is the binary workspace-sok of soksak-host, which cargo builds before the tests.

#![allow(dead_code)]

pub use crate::folder::setup_fixture_program;
pub use crate::platform::system::{
    UnwritableFolder, UserEnvironment, denied_reason, isolate_user_environment, unwritable_folder,
    user_path,
};
