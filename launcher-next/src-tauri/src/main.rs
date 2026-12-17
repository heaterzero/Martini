// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod profiles;
mod hardware;
mod shaders;

use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State, async_runtime};

#[derive(Default, Clone)]
struct ProfileState(Arc<Mutex<()>>);

#[derive(Default, Clone)]
struct AuditState(Arc<Mutex<()>>);

#[tauri::command]
async fn load_profile(app: AppHandle, state: State<'_, ProfileState>) -> Result<Option<String>, String> {
    let lock = state.inner().0.clone();
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    async_runtime::spawn_blocking(move || {
        let _guard = lock.lock().map_err(|_| "Profile storage is unavailable".to_owned())?;
        profiles::load(&dir).map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn load_previous_profile(app: AppHandle, state: State<'_, ProfileState>) -> Result<Option<String>, String> {
    let lock = state.inner().0.clone();
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    async_runtime::spawn_blocking(move || {
        let _guard = lock.lock().map_err(|_| "Profile storage is unavailable".to_owned())?;
        profiles::load_previous(&dir).map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn save_profile(app: AppHandle, state: State<'_, ProfileState>, text: String) -> Result<(), String> {
    let lock = state.inner().0.clone();
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    async_runtime::spawn_blocking(move || {
        let _guard = lock.lock().map_err(|_| "Profile storage is unavailable".to_owned())?;
        profiles::save(&dir, &text).map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn detect_hardware() -> Result<hardware::Snapshot, String> {
    async_runtime::spawn_blocking(hardware::cached).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn verify_stock_shaders(state: State<'_, AuditState>, folder: String) -> Result<shaders::Audit, String> {
    if folder.encode_utf16().count() > 32767 || folder.chars().any(|c| c as u32 <= 31) {
        return Err("Invalid shader folder".into());
    }
    let lock = state.inner().0.clone();
    async_runtime::spawn_blocking(move || {
        let _guard = lock.try_lock().map_err(|_| "Another shader audit is running".to_owned())?;
        shaders::audit(std::path::Path::new(&folder))
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn restore_stock_shaders(app: AppHandle, state: State<'_, AuditState>) -> Result<shaders::RestoredPack, String> {
    let lock = state.inner().0.clone();
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    async_runtime::spawn_blocking(move || {
        let _guard = lock.try_lock().map_err(|_| "Another shader operation is running".to_owned())?;
        shaders::restore_stock(&dir)
    }).await.map_err(|e| e.to_string())?
}

fn main() {
    tauri::Builder::default()
        .manage(ProfileState::default())
        .manage(AuditState::default())
        .invoke_handler(tauri::generate_handler![load_profile, load_previous_profile, save_profile, detect_hardware, verify_stock_shaders, restore_stock_shaders])
        .run(tauri::generate_context!())
        .expect("Martini launcher failed to start");
}
