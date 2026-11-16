//! Helpers shared by unit tests and integration tests through the `test-util` feature; the demo world and the
//! fakes for outside sources also ship in debug builds (ADR 0021, ADR 0022).

pub mod demo;
pub mod fakes;
#[cfg(any(test, feature = "test-util"))]
mod fixtures;
pub mod large;

#[cfg(any(test, feature = "test-util"))]
pub use fixtures::*;
