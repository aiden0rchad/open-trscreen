//! Shared by the player and the editor: the finished-picture file (`reel`) and the text the player draws itself (`live`).
//! Everything that opens, edits and converts media sits behind the `edit` feature, so the player stays tiny.
// Fixed-size pieces read better as plain chunks here, and compile to the same code.
#![allow(clippy::chunks_exact_to_as_chunks)]
pub mod live;
pub mod reel;

#[cfg(feature = "edit")]
pub mod clip;
#[cfg(feature = "edit")]
pub mod look;
#[cfg(feature = "edit")]
pub mod render;

/// The screen as people see it.
pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 240;
/// One finished picture: 240x320 (the panel is mounted sideways), RGB565, little-endian.
pub const FRAME_BYTES: usize = WIDTH * HEIGHT * 2;
