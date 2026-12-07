// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod archive;
mod blocking;
mod cancel_slot;
mod conflicts;
mod downloads;
mod error;
mod file_changes;
mod files;
mod games;
mod import_v1;
mod languages;
mod launch;
mod library;
mod licences;
mod load_order;
mod logs;
mod migrations;
mod nexus;
mod paths;
mod process;
mod profiles;
mod progress;
mod retries;
mod s7forge;
mod saves;
mod schemas;
mod settings;
mod steam;
mod time;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_window_state::StateFlags;

const APP_IDENTIFIER: &str = "spectra-mod-manager";
pub const DATABASE: &str = "spectra.db";
const PANIC_EVENT: &str = "backend-panic";

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            tracing::debug!("A second instance was refused: {args:?}");
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(
            tauri_plugin_7otion_sqlite::Builder::new()
                .migrations("app", migrations::app())
                .build(),
        )
        .manage(downloads::Downloads::default())
        .manage(launch::WatchedGames::default())
        .manage(library::request_thumbnails::ThumbnailRequests::default())
        .manage(library::scan_library::LibraryScans::default())
        .manage(library::install_mod::Installs::default())
        .manage(conflicts::ModIndexes::default())
        .setup(|app| {
            logs::init(app.handle())?;
            tracing::info!("Starting {APP_IDENTIFIER}");
            install_panic_hook(app.handle().clone());
            tauri::async_runtime::block_on(settings::ensure_folders(app.handle()))?;
            tauri::async_runtime::block_on(
                library::mods_folder::ModsFolder::trash_leftover_staging(app.handle()),
            );
            tracing::info!("Tauri setup complete");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            conflicts::conflict_files::conflict_files,
            conflicts::conflict_items::conflict_items,
            conflicts::index_mods::index_mods,
            conflicts::profile_conflicts::profile_conflicts,
            conflicts::record_rows::record_rows,
            conflicts::record_tree::record_tree,
            conflicts::rival_tables::rival_tables,
            games::check_game_folder::check_game_folder,
            games::detect_games::detect_games,
            games::installed_game_version::installed_game_version,
            downloads::discard_download_file::discard_download_file,
            downloads::pause_download::pause_download,
            downloads::start_download::start_download,
            games::list_games::list_games,
            import_v1::find_v1_data::find_v1_data,
            import_v1::move_v1_mod::move_v1_mod,
            import_v1::read_v1_data::read_v1_data,
            languages::export_language_template::export_language_template,
            languages::install_language_pack::install_language_pack,
            languages::list_language_packs::list_language_packs,
            languages::read_language_file::read_language_file,
            launch::force_quit_game::force_quit_game,
            launch::launch_game::launch_game,
            launch::watch_game::watch_game,
            library::cancel_install::cancel_install,
            library::cancel_library_scan::cancel_library_scan,
            library::inspect_install_source::inspect_install_source,
            library::install_inputs::install_inputs,
            library::install_mod::install_mod,
            library::open_in_editor::open_in_editor,
            library::open_mod_folder::open_mod_folder,
            library::remove_mods::remove_mods,
            library::request_thumbnails::request_thumbnails,
            library::scan_library::scan_library,
            library::set_cover_image::set_cover_image,
            licences::open_third_party_licences::open_third_party_licences,
            load_order::sort_load_order::sort_load_order,
            logs::log_frontend_error::log_frontend_error,
            logs::open_logs_folder::open_logs_folder,
            nexus::adopt_nexus_key::adopt_nexus_key,
            nexus::connect_nexus::connect_nexus,
            nexus::disconnect_nexus::disconnect_nexus,
            nexus::has_nexus_key::has_nexus_key,
            nexus::nexus_download_url::nexus_download_url,
            nexus::nexus_mod_details::nexus_mod_details,
            nexus::resolve_nxm_link::resolve_nxm_link,
            nexus::set_nxm_handler::set_nxm_handler,
            profiles::parse_shared_profile::parse_shared_profile,
            profiles::read_shared_profile::read_shared_profile,
            profiles::write_shared_profile::write_shared_profile,
            s7forge::install_s7forge::install_s7forge,
            s7forge::latest_s7forge_version::latest_s7forge_version,
            s7forge::s7forge_installed::s7forge_installed,
            s7forge::s7forge_version::s7forge_version,
            schemas::check_schema_update::check_schema_update,
            schemas::install_schema::install_schema,
            schemas::schema_status::schema_status,
            saves::delete_save::delete_save,
            saves::list_saves::list_saves,
            saves::open_saves_folder::open_saves_folder,
            saves::read_save_slow_extra::read_save_slow_extra,
            saves::read_saves::read_saves,
            settings::move_folder::move_folder,
            settings::system_date_pattern::system_date_pattern,
            steam::fetch_collection::fetch_collection,
            steam::fetch_download_progress::fetch_download_progress,
            steam::fetch_mod_details::fetch_mod_details,
            steam::fetch_subscription_times::fetch_subscription_times,
            steam::force_update_mods::force_update_mods,
            steam::steam_status::steam_status,
            steam::subscribe_mods::subscribe_mods,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn install_panic_hook(app: AppHandle) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);

        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".to_owned());
        let origin = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "unknown location".to_owned());

        tracing::error!(%origin, "backend panic: {payload}");
        if let Err(error) = app.emit(PANIC_EVENT, format!("{payload} ({origin})")) {
            tracing::warn!("couldn't report the panic: {error}");
        }
    }));
}
