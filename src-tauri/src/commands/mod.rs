//! Ponte fina entre a interface e o core.
use crate::core::{
    Result,
    apps::{Closable, Freed},
    backup::Summary,
    content::{DateItem, Show},
    images::{Crop, Measured},
    luma::{Rotation, Weather, Widget},
    service::{Content, Gallery, Service, Status, Target},
    ssh::SshState,
    tvmaze::{Episode, Found},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use serde_json::Value;
use std::{net::Ipv4Addr, path::PathBuf};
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

#[derive(Serialize)]
pub struct Source {
    width: u32,
    height: u32,
    jpeg: String,
}

#[tauri::command]
pub async fn gallery(core: Core<'_>) -> Result<Gallery> {
    core.gallery().await
}

#[tauri::command]
pub async fn thumbnail(core: Core<'_>, id: String) -> Result<String> {
    Ok(STANDARD.encode(core.thumbnail(&id).await?))
}

#[tauri::command]
pub async fn copy_originals(core: Core<'_>) -> Result<()> {
    core.copy_originals().await
}

#[tauri::command]
pub async fn open_image(core: Core<'_>, path: PathBuf) -> Result<Source> {
    let opened = core.open_image(&path).await?;
    Ok(Source { width: opened.width, height: opened.height, jpeg: STANDARD.encode(opened.preview) })
}

#[tauri::command]
pub async fn measure(core: Core<'_>, path: PathBuf, crop: Crop) -> Result<Measured> {
    core.measure(&path, crop).await
}

#[tauri::command]
pub async fn add_background(
    core: Core<'_>,
    path: PathBuf,
    crop: Crop,
    accept_untested: bool,
) -> Result<()> {
    core.add_background(&path, crop, accept_untested).await
}

#[tauri::command]
pub async fn remove_backgrounds(
    core: Core<'_>,
    ids: Vec<String>,
    accept_untested: bool,
) -> Result<()> {
    core.remove_backgrounds(ids, accept_untested).await
}

#[tauri::command]
pub async fn set_greeting(core: Core<'_>, name: String, accept_untested: bool) -> Result<()> {
    core.set_greeting(&name, accept_untested).await
}

#[tauri::command]
pub async fn closable_apps(core: Core<'_>) -> Result<Closable> {
    core.closable_apps().await
}

#[tauri::command]
pub async fn close_apps(core: Core<'_>, ids: Vec<String>) -> Result<Freed> {
    core.close_apps(&ids).await
}

#[tauri::command]
pub async fn widgets(core: Core<'_>) -> Result<Vec<Widget>> {
    core.widgets().await
}

#[tauri::command]
pub async fn arrange_widget(
    core: Core<'_>,
    widget: Value,
    target: Target,
    accept_untested: bool,
) -> Result<()> {
    core.arrange_widget(widget, target, accept_untested).await
}

#[tauri::command]
pub async fn set_weather(
    core: Core<'_>,
    widget: Value,
    weather: Weather,
    accept_untested: bool,
) -> Result<()> {
    core.set_weather(widget, weather, accept_untested).await
}

#[tauri::command]
pub async fn dates(core: Core<'_>) -> Result<Content<DateItem>> {
    core.dates().await
}

#[tauri::command]
pub async fn save_dates(
    core: Core<'_>,
    items: Vec<DateItem>,
    revision: Option<String>,
    force: bool,
    accept_untested: bool,
) -> Result<()> {
    core.save_dates(items, revision, force, accept_untested).await
}

#[tauri::command]
pub async fn shows(core: Core<'_>) -> Result<Content<Show>> {
    core.shows().await
}

#[tauri::command]
pub async fn save_shows(
    core: Core<'_>,
    items: Vec<Show>,
    revision: Option<String>,
    force: bool,
    accept_untested: bool,
) -> Result<()> {
    core.save_shows(items, revision, force, accept_untested).await
}

#[tauri::command]
pub async fn search_shows(core: Core<'_>, text: String) -> Result<Vec<Found>> {
    core.search_shows(&text).await
}

#[tauri::command]
pub async fn next_episode(core: Core<'_>, id: u32) -> Result<Episode> {
    core.next_episode(id).await
}
