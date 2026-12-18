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
        .plugin(tauri_plugin_notification::init())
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
            commands::settings_commands::list_available_plugins,
            commands::settings_commands::list_enabled_plugins,
            commands::settings_commands::set_enabled_plugins,
            commands::settings_commands::list_scan_profiles,
            commands::settings_commands::save_scan_profile,
            commands::settings_commands::delete_scan_profile,
            commands::settings_commands::get_deletion_behavior,
            commands::settings_commands::set_deletion_behavior,
            commands::history_commands::list_history,
            commands::history_commands::locate_in_trash,
            commands::dashboard_commands::get_workspace_dashboard,
            commands::report_commands::generate_report,
            commands::report_commands::write_text_file,
            commands::report_commands::get_report_branding,
            commands::report_commands::set_report_branding,
            commands::system_plus_commands::scan_system_residues,
            commands::custom_cleanup_commands::list_custom_rules,
            commands::custom_cleanup_commands::save_custom_rule,
            commands::custom_cleanup_commands::delete_custom_rule,
            commands::custom_cleanup_commands::evaluate_custom_rule,
            commands::toolkit_commands::toolkit_check_health,
            commands::toolkit_commands::toolkit_health_presentation,
            commands::toolkit_commands::toolkit_preview_space,
            commands::toolkit_commands::toolkit_free_space,
            commands::toolkit_commands::toolkit_list_tweaks,
            commands::toolkit_commands::toolkit_apply_tweaks,
            commands::toolkit_commands::toolkit_apply_recommended,
            commands::toolkit_commands::toolkit_restore_tweak,
            commands::toolkit_commands::toolkit_list_maintenance,
            commands::toolkit_commands::toolkit_run_maintenance,
            commands::toolkit_commands::toolkit_list_startup,
            commands::toolkit_commands::toolkit_set_startup,
            commands::toolkit_commands::toolkit_list_apps,
            commands::toolkit_commands::toolkit_uninstall_app,
            commands::toolkit_commands::toolkit_list_services,
            commands::toolkit_commands::toolkit_set_service,
            commands::toolkit_commands::toolkit_measure_directory,
            commands::toolkit_commands::toolkit_journal,
            commands::toolkit_commands::toolkit_memory_overview,
            commands::toolkit_commands::toolkit_memory_plan,
            commands::toolkit_commands::toolkit_memory_apply,
            commands::toolkit_commands::toolkit_memory_wake,
            commands::toolkit_commands::toolkit_memory_set_permission,
            commands::toolkit_commands::toolkit_memory_settings,
            commands::toolkit_commands::toolkit_memory_set_settings,
            commands::toolkit_commands::toolkit_memory_auto_pass,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
