//! Compiles every `rust [Laravel Rust]` example in `docs/`, which `build.rs` extracts.

include!(concat!(env!("OUT_DIR"), "/documentation.rs"));

// The models and the `Hit` enum the guide's examples use, which they import from `crate::models`.
// The docs' own example checks run the examples against the same file.
#[path = "../docs/scripts/rust-examples/prelude.rs"]
#[allow(unused_imports)]
mod models;

// The guide leaves out the imports of the application's models, as its Laravel PHP examples do.
#[allow(unused_imports)]
use models::*;
