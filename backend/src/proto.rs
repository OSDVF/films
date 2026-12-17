//! Generated protobuf transport types.
//!
//! The Rust bindings are produced by `prost-build` in `build.rs` from the
//! definitions in `proto/record.proto` and land in `$OUT_DIR/films.rs`.
//! Run `bun run gen:backend` (a plain `cargo build`) to regenerate them.

pub mod films {
    include!(concat!(env!("OUT_DIR"), "/films.rs"));
}

pub use films::*;
