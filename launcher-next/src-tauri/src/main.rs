// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod profiles;

use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State, async_runtime};

#[derive(Default, Clone)]
struct ProfileState(Arc<Mutex<()>>);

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
async fn save_profile(app: AppHandle, state: State<'_, ProfileState>, text: String) -> Result<(), String> {
    let lock = state.inner().0.clone();
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    async_runtime::spawn_blocking(move || {
        let _guard = lock.lock().map_err(|_| "Profile storage is unavailable".to_owned())?;
        profiles::save(&dir, &text).map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

fn main() {
    tauri::Builder::default()
        .manage(ProfileState::default())
        .invoke_handler(tauri::generate_handler![load_profile, save_profile])
        .run(tauri::generate_context!())
        .expect("Martini launcher failed to start");
}
