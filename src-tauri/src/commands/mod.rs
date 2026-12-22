//! Ponte fina entre a interface e o core.
use crate::core::{
    Result,
    backup::Summary,
    luma::Rotation,
    service::{Service, Status},
    ssh::SshState,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use std::net::Ipv4Addr;
use tauri::State;

type Core<'a> = State<'a, Service>;

#[derive(Serialize)]
pub struct Preview {
    key: String,
    on_screen: bool,
    jpeg: String,
}

#[tauri::command]
pub async fn status(core: Core<'_>) -> Result<Status> {
    core.status().await
}

#[tauri::command]
pub async fn check_ssh(core: Core<'_>) -> Result<SshState> {
    core.ssh().await
}

#[tauri::command]
pub async fn pair(core: Core<'_>, host: String, pin: String) -> Result<()> {
    core.pair(&host, &pin).await
}

#[tauri::command]
pub async fn discover(core: Core<'_>) -> Result<Vec<Ipv4Addr>> {
    core.discover().await
}

#[tauri::command]
pub async fn move_to(core: Core<'_>, host: String) -> Result<()> {
    core.move_to(&host).await
}

#[tauri::command]
pub async fn set_glasshouse_token(core: Core<'_>, token: String) -> Result<()> {
    core.set_glasshouse_token(&token).await
}

#[tauri::command]
pub async fn preview(core: Core<'_>, known: Option<String>) -> Result<Option<Preview>> {
    Ok(core.frame(known.as_deref()).await?.map(|frame| Preview {
        key: frame.key,
        on_screen: frame.on_screen,
        jpeg: STANDARD.encode(frame.jpeg),
    }))
}

#[tauri::command]
pub async fn history(core: Core<'_>) -> Result<Vec<Summary>> {
    Ok(core.history())
}

#[tauri::command]
pub async fn set_rotation(core: Core<'_>, rotation: Rotation, accept_untested: bool) -> Result<()> {
    core.set_rotation(rotation, accept_untested).await
}

#[tauri::command]
pub async fn undo(core: Core<'_>, id: u64, force: bool, accept_untested: bool) -> Result<()> {
    core.undo(id, force, accept_untested).await
}
