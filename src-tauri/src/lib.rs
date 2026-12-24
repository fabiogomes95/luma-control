//! Monta o app: janela única, pastas de dados e os comandos da interface.
mod commands;
pub mod core;

use crate::core::{
    secrets::SystemKeyring,
    service::{Ports, Service},
};
use std::sync::Arc;
use tauri::Manager;

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let paths = app.path();
            app.manage(Service::new(
                paths.app_config_dir()?,
                paths.app_data_dir()?,
                Arc::new(SystemKeyring),
                Ports::default(),
            ));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::check_ssh,
            commands::pair,
            commands::discover,
            commands::move_to,
            commands::set_glasshouse_token,
            commands::preview,
            commands::history,
            commands::set_rotation,
            commands::undo,
            commands::gallery,
            commands::thumbnail,
            commands::copy_originals,
            commands::open_image,
            commands::measure,
            commands::add_background,
            commands::remove_backgrounds,
            commands::set_greeting,
            commands::closable_apps,
            commands::close_apps,
            commands::widgets,
            commands::arrange_widget,
            commands::set_weather,
            commands::dates,
            commands::save_dates,
            commands::shows,
            commands::save_shows,
            commands::search_shows,
            commands::next_episode,
        ])
        .run(tauri::generate_context!())
}
