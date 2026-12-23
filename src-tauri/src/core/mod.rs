//! Regras do app. Não depende do Tauri.
pub mod apps;
pub mod backup;
pub mod config;
pub mod content;
pub mod discovery;
pub mod error;
pub mod glasshouse;
pub mod images;
pub mod luma;
pub mod originals;
pub mod secrets;
pub mod service;
pub mod ssh;
pub mod tvmaze;

pub use error::{Error, Result};
