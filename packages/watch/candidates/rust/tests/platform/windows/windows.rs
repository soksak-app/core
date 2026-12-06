//! The candidates of the Rust file watch on Windows: none, because the file watch library is not implemented on Windows.

use crate::Candidate;

pub fn candidates() -> Vec<Candidate> {
    Vec::new()
}
