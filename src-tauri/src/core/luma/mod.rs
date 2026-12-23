//! Cliente da página oficial do Luma.
mod client;
mod model;
mod widgets;

pub use client::{Frame, LumaClient};
pub(crate) use client::{body, http};
pub use model::{Background, Rotation, Snapshot, Version};
pub use widgets::{COLUMNS, Place, ROWS, Weather, Widget};

/// Id de uma foto enviada pelo usuário. Vira nome de arquivo, por isso é conferido por inteiro.
pub fn is_photo(id: &str) -> bool {
    id.strip_prefix("custom-").is_some_and(|hex| {
        hex.len() == 32 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

pub const PORT: u16 = 8787;
/// Versões do Luma com que a gravação foi testada.
pub const TESTED: &[&str] = &["3.26.0"];
