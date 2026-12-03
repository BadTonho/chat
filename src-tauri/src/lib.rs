mod link;
#[cfg(all(windows, target_arch = "x86_64"))]
mod updates;
mod ws;

use std::sync::Mutex;
use tauri::{AppHandle, State, WebviewWindow};

#[derive(Default)]
struct Conn(Mutex<Option<tauri::async_runtime::JoinHandle<()>>>);

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
enum UpdateAction {
    Startup,
    Check,
    Install,
}

#[derive(serde::Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum UpdateStatus {
    Unavailable,
    #[cfg(all(windows, target_arch = "x86_64"))]
    Current,
    #[cfg(all(windows, target_arch = "x86_64"))]
    Ready {
        version: String,
    },
    #[cfg(all(windows, target_arch = "x86_64"))]
    Installing,
}

#[tauri::command]
async fn app_update(app: AppHandle, action: UpdateAction) -> Result<UpdateStatus, String> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        updates::run(&app, action).await.map_err(|error| {
            eprintln!("Falha na atualização: {error}");
            "Não foi possível concluir a atualização. Tente novamente.".into()
        })
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        let _ = (app, action);
        Ok(UpdateStatus::Unavailable)
    }
}

#[tauri::command]
fn connect(app: AppHandle, state: State<Conn>, link: String) -> Result<(), String> {
    let url = link::to_ws_url(&link)?;
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    if let Some(old) = guard.take() {
        old.abort();
    }
    *guard = Some(tauri::async_runtime::spawn(ws::run(app, url)));
    Ok(())
}

#[tauri::command]
fn disconnect(state: State<Conn>) {
    if let Ok(mut g) = state.0.lock() {
        if let Some(h) = g.take() {
            h.abort();
        }
    }
}

#[tauri::command]
fn set_overlay(window: WebviewWindow, on: bool) -> Result<(), String> {
    window.set_always_on_top(on).map_err(|e| e.to_string())?;
    window.set_decorations(!on).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Conn::default())
        .invoke_handler(tauri::generate_handler![
            connect,
            disconnect,
            set_overlay,
            app_update
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
