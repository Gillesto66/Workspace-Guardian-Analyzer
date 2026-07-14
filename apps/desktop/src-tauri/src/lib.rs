mod commands;
mod composition;
mod events;
mod state;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(composition::build_state())
        .invoke_handler(tauri::generate_handler![
            commands::scan_commands::start_scan,
            commands::scan_commands::cancel_scan,
            commands::cleanup_commands::execute_cleanup,
            commands::settings_commands::list_favorites,
            commands::settings_commands::add_favorite,
            commands::settings_commands::remove_favorite,
            commands::settings_commands::list_exclusions,
            commands::settings_commands::add_exclusion,
            commands::settings_commands::remove_exclusion,
            commands::history_commands::list_history,
            commands::report_commands::generate_report,
            commands::report_commands::write_text_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
