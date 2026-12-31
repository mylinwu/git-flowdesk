#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agent;
mod api;
mod commit;
mod comparison;
mod conflict;
mod editor;
mod merge;
mod pending;
mod process;
mod promotion;
mod remote;
mod repository;
mod sample;
mod shelf;
mod store;
#[cfg(test)]
mod tests;
mod worktree;

use tauri::Manager;
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let path = app.path().app_local_data_dir()?;
            let path = std::env::var_os("FLOWDESK_HOME")
                .map(std::path::PathBuf::from)
                .filter(|v| v.is_absolute())
                .unwrap_or(path);
            let mut core = store::Core::new(path).map_err(std::io::Error::other)?;
            if let Some(dir) = std::env::args_os().skip_while(|v| v != "--repo").nth(1) {
                match process::canonical(std::path::Path::new(&dir)).and_then(|p| {
                    core.add(&p)?;
                    Ok(process::path_label(&p))
                }) {
                    Ok(path) => core.startup_path = path,
                    Err(e) => core.startup_error = e,
                }
            }
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(Some(monitor)) = window.current_monitor() {
                    let area = monitor
                        .work_area()
                        .size
                        .to_logical::<f64>(monitor.scale_factor());
                    if area.width < 1420.0 || area.height < 906.0 {
                        let _ = window.maximize();
                    }
                }
            }
            app.manage(std::sync::Arc::new(core));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api::request])
        .run(tauri::generate_context!())
        .expect("FlowDesk 启动失败");
}
