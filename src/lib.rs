//! Hello Melody — Rust rewrite of an OPOv1 RFCOMM earbud control studio.
//!
//! Credit: started from the ideas in XYRDO's OneMinus + Buds
//! (https://github.com/XYRDO/oneminus-buds). This crate is a separate rewrite
//! with its own bridge, API, and feature work.

pub mod audio;
pub mod bluetooth;
pub mod protocol;
pub mod server;
pub mod session;
pub mod update;
