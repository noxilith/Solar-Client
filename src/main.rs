// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod content;
mod defaults;
mod discord;
mod importers;
mod qol;
mod updater;
mod instances;
mod launcher;
mod loaders;
mod settings;
mod shared_options;
mod solar_mod;
mod manifest;
mod mods;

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
    instance_id: String,
    username: String,
) -> Result<(), String> {
    let events = events(app);
    flat(tauri::async_runtime::spawn_blocking(move || launcher::launch(events, instance_id, username)).await)
}

#[tauri::command]
fn instances_list() -> Result<Vec<instances::Instance>, String> {
    instances::list().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn instances_create(
    name: String,
    version_id: String,
    version_url: String,
    loader: String,
    memory_mb: Option<u32>,
) -> Result<instances::Instance, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            instances::create(&name, &version_id, &version_url, &loader, memory_mb)
        })
        .await,
    )
}

#[tauri::command]
async fn defaults_install(instance_id: String) -> Result<Vec<String>, String> {
    flat(tauri::async_runtime::spawn_blocking(move || defaults::install(&instance_id)).await)
}

#[tauri::command]
fn instances_set_extras(id: String, group: String, java_path: String, shared_options: bool, solar_mod: bool) -> Result<instances::Instance, String> {
    instances::set_extras(&id, &group, &java_path, shared_options, solar_mod).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn instances_set_icon(id: String, preset: String) -> Result<instances::Instance, String> {
    instances::set_icon_preset(&id, &preset).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn instances_upload_icon(id: String, png: String) -> Result<instances::Instance, String> {
    instances::set_icon_image(&id, &png).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn instances_icons() -> std::collections::HashMap<String, String> {
    instances::custom_icons()
}

#[tauri::command]
fn instances_set_settings(id: String, settings: instances::InstanceSettings) -> Result<instances::Instance, String> {
    instances::set_settings(&id, settings).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn instances_duplicate(id: String) -> Result<instances::Instance, String> {
    flat(tauri::async_runtime::spawn_blocking(move || instances::duplicate(&id)).await)
}

/// Writes `<Downloads>/<name>.zip` and returns where it went.
#[tauri::command]
async fn instances_export(id: String) -> Result<String, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            let inst = instances::get(&id)?;
            let dir = dirs::download_dir().or_else(dirs::home_dir).ok_or_else(|| anyhow::anyhow!("No Downloads folder"))?;
            let safe: String = inst.name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
            let mut dest = dir.join(format!("{safe}.zip"));
            let mut n = 2;
            while dest.exists() {
                dest = dir.join(format!("{safe}-{n}.zip"));
                n += 1;
            }
            let dest_s = dest.to_string_lossy().to_string();
            instances::export(&id, &dest_s)?;
            Ok(dest_s)
        })
        .await,
    )
}

/// Import from a zip the page read (a browser file input has no real path). Handles Solar Client
/// exports, Modrinth `.mrpack` files and CurseForge modpack zips.
#[tauri::command]
async fn instances_import(app: tauri::AppHandle, data: String) -> Result<instances::Instance, String> {
    use base64::Engine;
    let ev = events(app);
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| anyhow::anyhow!("The file could not be read"))?;
            let tmp = std::env::temp_dir().join(format!("solar-import-{}.zip", std::process::id()));
            std::fs::write(&tmp, bytes)?;
            let is_solar = std::fs::File::open(&tmp)
                .ok()
                .and_then(|f| zip::ZipArchive::new(f).ok())
                .is_some_and(|mut z| z.by_name("instance.json").is_ok());
            let res = if is_solar { instances::import(&tmp.to_string_lossy()) } else { importers::import_pack(&ev, &tmp) };
            let _ = std::fs::remove_file(&tmp);
            res
        })
        .await,
    )
}

/// Instances found in other launchers on this computer.
#[tauri::command]
async fn import_detect() -> Vec<importers::Foreign> {
    tauri::async_runtime::spawn_blocking(importers::detect).await.unwrap_or_default()
}

#[tauri::command]
async fn import_foreign(app: tauri::AppHandle, path: String) -> Result<instances::Instance, String> {
    let ev = events(app);
    flat(tauri::async_runtime::spawn_blocking(move || importers::import_foreign(&ev, &path)).await)
}

#[tauri::command]
async fn java_detect() -> Vec<qol::JavaInstall> {
    tauri::async_runtime::spawn_blocking(qol::detect_java).await.unwrap_or_default()
}

#[tauri::command]
fn logs_list(instance_id: String) -> Result<Vec<qol::LogFile>, String> {
    qol::logs(&instance_id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn log_read(instance_id: String, path: String) -> Result<String, String> {
    qol::read_log(&instance_id, &path).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn log_share(instance_id: String, path: String) -> Result<String, String> {
    flat(tauri::async_runtime::spawn_blocking(move || qol::share_log(&instance_id, &path)).await)
}

#[tauri::command]
fn worlds_info(instance_id: String) -> Result<qol::Worlds, String> {
    qol::worlds(&instance_id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn world_backup(instance_id: String, world: String) -> Result<String, String> {
    flat(tauri::async_runtime::spawn_blocking(move || qol::backup_world(&instance_id, &world)).await)
}

#[tauri::command]
async fn backup_restore(instance_id: String, file: String) -> Result<String, String> {
    flat(tauri::async_runtime::spawn_blocking(move || qol::restore_backup(&instance_id, &file)).await)
}

#[tauri::command]
async fn worlds_backup_all(instance_id: String) -> Result<usize, String> {
    flat(tauri::async_runtime::spawn_blocking(move || qol::backup_all(&instance_id)).await)
}

#[tauri::command]
fn world_delete(instance_id: String, world: String) -> Result<(), String> {
    qol::delete_world(&instance_id, &world).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn backup_delete(instance_id: String, file: String) -> Result<(), String> {
    qol::delete_backup(&instance_id, &file).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn screenshots_list(instance_id: String) -> Result<Vec<qol::Shot>, String> {
    qol::screenshots(&instance_id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn screenshot_data(instance_id: String, name: String) -> Result<String, String> {
    qol::screenshot_data(&instance_id, &name).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn screenshot_open(instance_id: String, name: String) -> Result<(), String> {
    qol::screenshot_open(&instance_id, &name).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn screenshot_delete(instance_id: String, name: String) -> Result<(), String> {
    qol::screenshot_delete(&instance_id, &name).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn mods_dependents(instance_id: String, kind: String, world: Option<String>, file_name: String) -> Result<Vec<String>, String> {
    mods::Target::new(&kind, world.as_deref())
        .and_then(|t| mods::dependents(&instance_id, &t, &file_name))
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn mods_unused(instance_id: String, kind: String) -> Result<Vec<mods::InstalledMod>, String> {
    mods::Target::new(&kind, None).and_then(|t| mods::unused_dependencies(&instance_id, &t)).map_err(|e| format!("{e:#}"))
}

#[derive(serde::Serialize)]
struct Compat {
    incompatible: Vec<mods::Incompatible>,
    untracked: usize,
}

#[tauri::command]
async fn mods_compat(instance_id: String, version: String, loader: String) -> Result<Compat, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            mods::compat_check(&instance_id, &version, &loader).map(|(incompatible, untracked)| Compat { incompatible, untracked })
        })
        .await,
    )
}

#[tauri::command]
async fn mods_migrate(instance_id: String, disable: bool) -> Result<mods::Migration, String> {
    flat(tauri::async_runtime::spawn_blocking(move || mods::migrate(&instance_id, disable)).await)
}

#[tauri::command]
async fn mods_adopt(instance_id: String) -> Result<usize, String> {
    flat(tauri::async_runtime::spawn_blocking(move || mods::adopt_local(&instance_id)).await)
}

#[tauri::command]
async fn mods_update_all(instance_id: String) -> Result<usize, String> {
    flat(tauri::async_runtime::spawn_blocking(move || mods::update_all(&instance_id)).await)
}

#[tauri::command]
async fn launcher_update() -> Result<Option<updater::Release>, String> {
    flat(tauri::async_runtime::spawn_blocking(updater::check).await)
}

/// Downloads and starts the Windows installer, then quits so it can replace the files.
#[tauri::command]
async fn launcher_install_update(app: tauri::AppHandle) -> Result<(), String> {
    flat(tauri::async_runtime::spawn_blocking(updater::install_latest).await)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn net_offline() -> bool {
    manifest::OFFLINE.load(std::sync::atomic::Ordering::Relaxed)
}

#[tauri::command]
fn discord_available() -> bool {
    discord::available()
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
async fn instances_update(
    id: String,
    name: String,
    version_id: String,
    version_url: String,
    loader: String,
    memory_mb: Option<u32>,
) -> Result<instances::Instance, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            instances::update(&id, &name, &version_id, &version_url, &loader, memory_mb)
        })
        .await,
    )
}

#[tauri::command]
async fn mods_search(
    source: String,
    instance_id: String,
    kind: String,
    query: String,
    offset: u32,
    sort: String,
) -> Result<mods::SearchResult, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            mods::search(&source, &instance_id, &mods::Target::new(&kind, None)?, &query, offset, &sort)
        })
        .await,
    )
}

#[tauri::command]
async fn mods_install(
    source: String,
    instance_id: String,
    kind: String,
    world: Option<String>,
    project_id: String,
) -> Result<Vec<mods::InstalledMod>, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            mods::install(&source, &instance_id, &mods::Target::new(&kind, world.as_deref())?, &project_id)
        })
        .await,
    )
}

#[tauri::command]
fn mods_installed(instance_id: String, kind: String, world: Option<String>) -> Result<Vec<mods::InstalledMod>, String> {
    mods::Target::new(&kind, world.as_deref())
        .and_then(|t| mods::installed(&instance_id, &t))
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn mods_remove(instance_id: String, kind: String, world: Option<String>, file_name: String) -> Result<(), String> {
    content::remove(&instance_id, &kind, world.as_deref(), &file_name).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn mods_versions(instance_id: String, kind: String, source: String, project_id: String) -> Result<Vec<mods::VersionInfo>, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            mods::versions(&instance_id, &mods::Target::new(&kind, None)?, &source, &project_id)
        })
        .await,
    )
}

#[tauri::command]
async fn mods_set_version(
    instance_id: String,
    kind: String,
    world: Option<String>,
    file_name: String,
    version_id: String,
) -> Result<mods::InstalledMod, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || {
            mods::set_version(&instance_id, &mods::Target::new(&kind, world.as_deref())?, &file_name, &version_id)
        })
        .await,
    )
}

#[tauri::command]
fn mods_set_frozen(instance_id: String, kind: String, world: Option<String>, file_name: String, frozen: bool) -> Result<(), String> {
    mods::Target::new(&kind, world.as_deref())
        .and_then(|t| mods::set_frozen(&instance_id, &t, &file_name, frozen))
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn mods_set_enabled(instance_id: String, kind: String, world: Option<String>, file_name: String, enabled: bool) -> Result<(), String> {
    mods::Target::new(&kind, world.as_deref())
        .and_then(|t| mods::set_enabled(&instance_id, &t, &file_name, enabled))
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn mods_updates(instance_id: String, kind: String) -> Result<Vec<mods::Update>, String> {
    flat(
        tauri::async_runtime::spawn_blocking(move || mods::check_updates(&instance_id, &mods::Target::new(&kind, None)?)).await,
    )
}

#[tauri::command]
fn worlds_list(instance_id: String) -> Result<Vec<String>, String> {
    mods::worlds(&instance_id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn curseforge_builtin() -> bool {
    mods::builtin_key().is_some()
}

#[tauri::command]
fn content_list(instance_id: String) -> Result<content::Summary, String> {
    content::list(&instance_id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn content_add(instance_id: String, kind: String, file_name: String, data: String) -> Result<(), String> {
    content::add(&instance_id, &kind, &file_name, &data).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn content_remove(instance_id: String, kind: String, world: Option<String>, file_name: String) -> Result<(), String> {
    content::remove(&instance_id, &kind, world.as_deref(), &file_name).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn files_list(instance_id: String, path: String) -> Result<Vec<content::FileEntry>, String> {
    content::files(&instance_id, &path).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn instance_log(instance_id: String) -> Result<String, String> {
    content::read_log(&instance_id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn instance_open_folder(instance_id: String, path: String) -> Result<(), String> {
    content::open_folder(&instance_id, &path).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn settings_get() -> settings::Settings {
    settings::load()
}

#[tauri::command]
fn settings_set(settings: settings::Settings) -> Result<settings::Settings, String> {
    let saved = settings::save(settings).map_err(|e| format!("{e:#}"))?;
    discord::apply_setting();
    Ok(saved)
}

#[tauri::command]
fn system_info() -> settings::SystemInfo {
    settings::system_info()
}

#[tauri::command]
fn open_data_dir() -> Result<(), String> {
    let dir = launcher::data_root().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open::that(dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn instances_delete(id: String) -> Result<(), String> {
    // Goes to the trash; Settings can restore it.
    instances::trash(&id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn trash_list() -> Vec<instances::Trashed> {
    instances::trash_list()
}

#[tauri::command]
fn trash_restore(entry: String) -> Result<instances::Instance, String> {
    instances::trash_restore(&entry).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn trash_purge(entry: String) -> Result<(), String> {
    instances::trash_purge(&entry, 0).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn tray_available() -> bool {
    TRAY_OK.load(std::sync::atomic::Ordering::Relaxed)
}

/// True when the system tray icon was created (it needs libayatana-appindicator at runtime).
static TRAY_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::{
        Emitter, Manager,
        menu::{Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    let show = MenuItem::with_id(app, "show", "Open Solar Client", true, None::<&str>)?;
    let launch = MenuItem::with_id(app, "launch", "Launch selected instance", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &launch, &quit])?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
    let show_window = |app: &tauri::AppHandle| {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    };
    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("Solar Client")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show" => show_window(app),
            "launch" => {
                let _ = app.emit("tray-launch", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("main") {
                    if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
                        let _ = w.hide();
                    } else {
                        let _ = w.show();
                        let _ = w.unminimize();
                        let _ = w.set_focus();
                    }
                }
            }
        })
        .build(app)?;
    Ok(())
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
async fn auth_begin_browser(app: tauri::AppHandle) -> Result<String, String> {
    let ev = events(app);
    flat(tauri::async_runtime::spawn_blocking(move || auth::begin_browser(ev)).await)
}

#[tauri::command]
fn auth_accounts() -> Vec<auth::AccountSummary> {
    auth::accounts()
}

#[tauri::command]
async fn auth_switch(uuid: String) -> Result<auth::AccountInfo, String> {
    flat(tauri::async_runtime::spawn_blocking(move || auth::switch(&uuid)).await)
}

#[tauri::command]
fn auth_remove(uuid: String) -> Result<(), String> {
    auth::remove_account(&uuid).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn auth_go_offline() -> Result<(), String> {
    auth::go_offline().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn skin_upload(png: String, variant: String) -> Result<auth::AccountInfo, String> {
    flat(tauri::async_runtime::spawn_blocking(move || auth::set_skin_png(&png, &variant)).await)
}

#[tauri::command]
async fn skin_copy(name: String) -> Result<auth::AccountInfo, String> {
    flat(tauri::async_runtime::spawn_blocking(move || auth::copy_skin_from(&name)).await)
}

#[tauri::command]
async fn skin_reset() -> Result<auth::AccountInfo, String> {
    flat(tauri::async_runtime::spawn_blocking(auth::reset_skin).await)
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
fn auth_client_builtin() -> bool {
    auth::builtin_client_id().is_some()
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
    discord::start();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_manifest,
            launch_game,
            instances_list,
            instances_create,
            defaults_install,
            instances_set_extras,
            instances_set_settings,
            instances_set_icon,
            instances_upload_icon,
            instances_icons,
            instances_duplicate,
            instances_export,
            instances_import,
            import_detect,
            import_foreign,
            java_detect,
            logs_list,
            log_read,
            log_share,
            worlds_info,
            world_backup,
            backup_restore,
            worlds_backup_all,
            world_delete,
            backup_delete,
            screenshots_list,
            screenshot_data,
            screenshot_open,
            screenshot_delete,
            mods_update_all,
            mods_dependents,
            mods_unused,
            mods_compat,
            mods_migrate,
            mods_adopt,
            launcher_update,
            launcher_install_update,
            net_offline,
            discord_available,
            app_version,
            instances_update,
            mods_search,
            mods_install,
            mods_installed,
            mods_remove,
            worlds_list,
            mods_versions,
            mods_set_version,
            mods_set_frozen,
            mods_set_enabled,
            mods_updates,
            curseforge_builtin,
            content_list,
            content_add,
            content_remove,
            files_list,
            instance_log,
            instance_open_folder,
            settings_get,
            settings_set,
            system_info,
            open_data_dir,
            instances_delete,
            trash_list,
            trash_restore,
            trash_purge,
            tray_available,
            auth_restore,
            auth_begin_browser,
            auth_begin,
            auth_cancel,
            auth_accounts,
            auth_switch,
            auth_remove,
            auth_go_offline,
            skin_upload,
            skin_copy,
            skin_reset,
            auth_logout,
            auth_has_client_id,
            auth_client_builtin,
            auth_set_client_id,
            open_url
        ])
        .setup(|app| {
            // The tray needs libayatana-appindicator on Linux; without it the app simply has no tray.
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build_tray(app).is_ok())).unwrap_or(false);
            TRAY_OK.store(ok, std::sync::atomic::Ordering::Relaxed);
            let _ = instances::trash_purge("", 14);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if TRAY_OK.load(std::sync::atomic::Ordering::Relaxed) && settings::load().close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Solar Client");
}
