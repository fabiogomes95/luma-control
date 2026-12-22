//! Cliente da página oficial do Luma.
mod client;
mod model;

pub use client::{Frame, LumaClient};
pub(crate) use client::{body, http};
pub use model::{Rotation, Snapshot, Version};

pub const PORT: u16 = 8787;
/// Versões do Luma com que a gravação foi testada.
pub const TESTED: &[&str] = &["3.26.0"];
