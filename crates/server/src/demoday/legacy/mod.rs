//! `munsifim import-legacy`: data of the Node app (DemoDayMark SQLite) into
//! the Rust platform. See `import.rs` and docs/legacy-import.md.

mod import;
pub mod migrate;

pub use import::*;
