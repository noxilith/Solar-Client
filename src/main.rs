// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod launcher;
mod manifest;

use manifest::Manifest;

#[tauri::command]
async fn get_manifest() -> Result<Manifest, String> {
    // ureq is blocking; keep it off the async runtime threads.
    tauri::async_runtime::spawn_blocking(manifest::fetch)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn launch_game(
    app: tauri::AppHandle,
    id: String,
    url: String,
    username: String,
    memory_mb: u32,
) -> Result<(), String> {
    let events = events(app);
    tauri::async_runtime::spawn_blocking(move || launcher::launch(events, id, url, username, memory_mb))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

fn events(app: tauri::AppHandle) -> launcher::Events {
    use tauri::Emitter;
    launcher::Events::new(move |name, payload| {
        let _ = app.emit(name, payload);
    })
}

fn flat<T>(r: Result<anyhow::Result<T>, tauri::Error>) -> Result<T, String> {
    r.map_err(|e| e.to_string())?.map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn auth_restore() -> Result<Option<auth::AccountInfo>, String> {
    flat(tauri::async_runtime::spawn_blocking(auth::restore).await)
}

#[tauri::command]
async fn auth_begin(app: tauri::AppHandle) -> Result<auth::DeviceCode, String> {
    let ev = events(app);
    flat(tauri::async_runtime::spawn_blocking(move || auth::begin(ev)).await)
}

#[tauri::command]
fn auth_cancel() {
    auth::cancel();
}

#[tauri::command]
fn auth_logout() -> Result<(), String> {
    auth::logout().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn auth_has_client_id() -> bool {
    auth::client_id().is_some()
}

#[tauri::command]
fn auth_set_client_id(id: String) -> Result<(), String> {
    auth::set_client_id(&id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("only https links can be opened".into());
    }
    open::that(url).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_manifest,
            launch_game,
            auth_restore,
            auth_begin,
            auth_cancel,
            auth_logout,
            auth_has_client_id,
            auth_set_client_id,
            open_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running Solar Client");
}
