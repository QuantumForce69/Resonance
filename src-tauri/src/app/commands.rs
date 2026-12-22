use std::{collections::HashMap, sync::Mutex};

use tauri::{AppHandle, State};

use super::{
    alert, hotkeys,
    sink::{push_notice, Notices},
    wnd,
};
use crate::{
    error::{AudioError, Result},
    headset::{model::Connection, part::HeadsetPart, HeadsetHandle},
    model::{Command, MicConfig, UiState},
    profile::PartChoice,
    worker::WorkerHandle,
};

#[derive(Default)]
pub struct IconCache(Mutex<HashMap<String, Option<String>>>);

#[tauri::command]
pub async fn command(worker: State<'_, WorkerHandle>, cmd: Command) -> Result<()> {
    worker.command(cmd).await
}

#[tauri::command]
pub async fn get_state(worker: State<'_, WorkerHandle>) -> Result<UiState> {
    worker.state().await
}

#[tauri::command]
pub async fn get_app_icon(cache: State<'_, IconCache>, exe_path: String) -> Result<Option<String>> {
    if let Some(hit) = cache.0.lock().ok().and_then(|c| c.get(&exe_path).cloned()) {
        return Ok(hit);
    }
    let path = exe_path.clone();
    let icon =
        tauri::async_runtime::spawn_blocking(move || crate::win::exe_icon_png_base64(&path)).await.unwrap_or(None);
    if let Ok(mut c) = cache.0.lock() {
        c.insert(exe_path, icon.clone());
    }
    Ok(icon)
}

#[tauri::command]
pub async fn set_mic_hotkey(app: AppHandle, worker: State<'_, WorkerHandle>, config: MicConfig) -> Result<()> {
    hotkeys::apply(&app, &config).map_err(AudioError::Invalid)?;
    worker.command(Command::SetMicConfig { config }).await
}

#[tauri::command]
pub fn take_notices(notices: State<'_, Notices>) -> Vec<AudioError> {
    notices.0.lock().map(|mut n| std::mem::take(&mut *n)).unwrap_or_default()
}

/// Async on purpose: it may create the main window, and on Windows building a window from a synchronous
/// command deadlocks (the command runs inside a WebView2 callback on the main thread).
#[tauri::command]
pub async fn show_main(app: AppHandle) {
    wnd::close_flyout(&app);
    wnd::show_main(&app);
}

#[tauri::command]
pub async fn headset_command(
    headset: State<'_, crate::headset::HeadsetHandle>,
    cmd: crate::headset::model::HeadsetCommand,
) -> Result<()> {
    headset.command(cmd).await
}

#[tauri::command]
pub async fn get_headset(
    headset: State<'_, crate::headset::HeadsetHandle>,
) -> Result<crate::headset::model::HeadsetState> {
    headset.state().await
}

/// VB-Cable's download page (the only URL this command opens).
const VB_CABLE_URL: &str = "https://vb-audio.com/Cable/";

#[tauri::command]
pub fn open_vb_cable() {
    crate::win::open_url(VB_CABLE_URL);
}

async fn headset_part(headset: &HeadsetHandle) -> Option<HeadsetPart> {
    headset.state().await.ok().and_then(|s| HeadsetPart::from_state(&s))
}

#[tauri::command]
pub async fn save_profile(
    worker: State<'_, WorkerHandle>,
    headset: State<'_, HeadsetHandle>,
    name: String,
    parts: PartChoice,
) -> Result<()> {
    let snapshot = if parts.headphones { headset_part(&headset).await } else { None };
    worker.command(Command::SaveProfile { name, parts, headset: snapshot }).await
}

#[tauri::command]
pub async fn update_profile(
    worker: State<'_, WorkerHandle>,
    headset: State<'_, HeadsetHandle>,
    id: String,
) -> Result<()> {
    let snapshot = headset_part(&headset).await;
    worker.command(Command::UpdateProfile { id, headset: snapshot }).await
}

/// Applies the audio parts on the audio worker, then the headphone part through the headset manager.
#[tauri::command]
pub async fn apply_profile(
    app: AppHandle,
    worker: State<'_, WorkerHandle>,
    headset: State<'_, HeadsetHandle>,
    id: String,
) -> Result<()> {
    let parts =
        worker.state().await?.profiles.into_iter().find(|p| p.id == id).map(|p| p.parts.headphones).unwrap_or_default();
    worker.command(Command::ApplyProfile { id }).await?;
    if parts.is_empty() {
        return Ok(());
    }
    // The worker answers this only after it has told the headset manager about an output the profile just changed.
    worker.state().await?;
    let connected = headset.state().await.ok().filter(|s| s.connection == Connection::Connected).and_then(|s| s.model);
    let Some(model) = connected else {
        push_notice(
            &app,
            AudioError::Unavailable(
                "The headphones aren't connected, so their profile settings weren't applied".into(),
            ),
        );
        return Ok(());
    };
    let Some(part) = parts.into_iter().find(|p| p.model == model) else {
        let message = format!(
            "This profile has no {} settings. To add them, set up the headphones and choose Update",
            model.label()
        );
        push_notice(&app, AudioError::Unavailable(message));
        return Ok(());
    };
    for cmd in part.commands() {
        if let Err(e) = headset.command(cmd).await {
            push_notice(&app, e);
            break;
        }
    }
    Ok(())
}

#[tauri::command(async)]
pub fn get_autostart() -> Result<bool> {
    crate::win::startup::is_enabled()
}

#[tauri::command(async)]
pub fn set_autostart(enabled: bool) -> Result<()> {
    if enabled {
        crate::win::startup::enable()
    } else {
        crate::win::startup::disable()
    }
}

/// Async: the restart waits on the audio worker (up to a few seconds while the engine starts).
#[tauri::command]
pub async fn restart_audio(worker: State<'_, WorkerHandle>) -> Result<()> {
    worker.command(Command::RestartAudio).await
}

/// What the low battery popup should show.
#[tauri::command]
pub fn get_battery_alert(alerts: State<'_, alert::BatteryAlerts>) -> Option<alert::AlertView> {
    alerts.view()
}

/// The popup has finished showing alert `id`.
#[tauri::command]
pub async fn close_battery_alert(app: AppHandle, id: u32) {
    alert::close(&app, id).await;
}

#[tauri::command]
pub fn test_battery_alert(app: AppHandle) {
    alert::test(&app);
}
