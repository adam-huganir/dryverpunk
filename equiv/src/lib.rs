//! The equivalence harness: checks the hand-written core (`core/`, imported as `new`) against
//! the old core crate (`src/`, imported as `old`), which is frozen as the oracle
//! (docs/tasks/16-core-rewrite.md).
//!
//! Each module gets a test file in `tests/` with an adapter (a function that turns the new
//! API's inputs and outputs into the old one's) and three kinds of check: the old module's own
//! scenarios, property tests over random inputs and tick sequences, and byte goldens. This
//! library holds what they share.

pub mod compare;
pub mod recordings;

/// Both crates, so the tests can name them as `equiv::old` and `equiv::new` as well.
pub use {new, old};
