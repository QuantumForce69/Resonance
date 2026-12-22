//! What each `Command` from the interface, hotkeys, tray and Stream Deck does.

use super::AppCore;
use crate::{
    backend::AudioBackend,
    engine::ProcessingSettings,
    error::{AudioError, Result},
    model::*,
    settings::DevicePrefs,
};

pub(super) fn clamp01(v: f32) -> Result<f32> {
    if v.is_finite() {
        Ok(v.clamp(0.0, 1.0))
    } else {
        Err(AudioError::Invalid(format!("Invalid volume {v}")))
    }
}

impl<B: AudioBackend> AppCore<B> {
    pub fn apply(&mut self, cmd: Command) -> Result<()> {
        match cmd {
            Command::SetAppVolume { key, volume } => self.set_app_volume(&key, volume),
            Command::SetAppMute { key, muted } => self.set_app_mute(&key, muted),
            Command::SetAppOutput { key, device_id } => self.set_app_output(&key, device_id.as_deref()),
            Command::SetAppSend { key, level } => self.set_app_send(&key, level),
            Command::SetDeviceVolume { id, volume } => self.set_device_volume(&id, volume),
            Command::SetDeviceMute { id, muted } => self.set_device_mute(&id, muted),
            Command::SetDefaultDevice { id, role } => self.set_default_device(&id, role),
            Command::SetDeviceAlias { id, alias } => {
                let alias = alias.map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
                self.set_device_prefs(id, |p| p.alias = alias);
                Ok(())
            }
            Command::SetDeviceHidden { id, hidden } => {
                self.set_device_prefs(id, |p| p.hidden = hidden);
                Ok(())
            }
            Command::SetMicBoost { id, db } => self.set_mic_boost(&id, db),
            Command::SetMicMute { muted } => {
                let id = self.default_mic()?.id.clone();
                self.set_device_mute(&id, muted)
            }
            Command::ToggleMicMute => {
                let mic = self.default_mic()?;
                let (id, muted) = (mic.id.clone(), !mic.muted);
                self.set_device_mute(&id, muted)
            }
            Command::SetMicConfig { config } => {
                self.settings.mic = config.clone();
                self.state.mic = config;
                self.settings_dirty = true;
                Ok(())
            }
            Command::SetUiSettings { ui } => {
                self.settings.ui = ui.clone();
                self.state.ui = ui;
                self.settings_dirty = true;
                Ok(())
            }
            Command::ResetAppMemory => {
                self.settings.apps.clear();
                self.settings_dirty = true;
                Ok(())
            }
            Command::SetProcessing { processing } => self.set_processing(processing),
            Command::SaveProfile { name, parts, headset } => self.save_profile(&name, parts, headset),
            Command::UpdateProfile { id, headset } => self.update_profile(&id, headset),
            Command::RenameProfile { id, name } => self.rename_profile(&id, &name),
            Command::DeleteProfile { id } => self.delete_profile(&id),
            Command::ApplyProfile { id } => self.apply_profile(&id),
            Command::RestartAudio => Err(AudioError::Invalid("Restart audio is handled by the audio worker".into())),
        }
    }

    fn set_app_volume(&mut self, key: &str, volume: f32) -> Result<()> {
        let v = clamp01(volume)?;
        for sid in self.app(key)?.session_ids.clone() {
            self.backend.set_session_volume(&sid, v)?;
        }
        self.patch_app(key, |a| a.volume = v);
        Ok(())
    }

    fn set_app_mute(&mut self, key: &str, muted: bool) -> Result<()> {
        for sid in self.app(key)?.session_ids.clone() {
            self.backend.set_session_mute(&sid, muted)?;
        }
        self.patch_app(key, |a| a.muted = muted);
        Ok(())
    }

    fn set_app_output(&mut self, key: &str, device_id: Option<&str>) -> Result<()> {
        if !self.backend.routing_available() {
            return Err(AudioError::Unavailable(
                "Per-app output routing isn't available on this version of Windows".into(),
            ));
        }
        if let Some(id) = device_id {
            self.device(id)?;
        }
        for pid in self.app(key)?.pids.clone() {
            self.backend.set_app_output(pid, device_id)?;
        }
        self.refresh()?;
        Ok(())
    }

    fn set_device_volume(&mut self, id: &str, volume: f32) -> Result<()> {
        let v = clamp01(volume)?;
        self.device(id)?;
        self.backend.set_device_volume(id, v)?;
        self.patch_device(id, |d| d.volume = v);
        Ok(())
    }

    fn set_device_mute(&mut self, id: &str, muted: bool) -> Result<()> {
        self.device(id)?;
        self.backend.set_device_mute(id, muted)?;
        self.patch_device(id, |d| d.muted = muted);
        Ok(())
    }

    fn set_default_device(&mut self, id: &str, role: Role) -> Result<()> {
        self.device(id)?;
        self.backend.set_default_device(id, role)?;
        self.refresh()?;
        Ok(())
    }

    /// Changes a device's saved name or visibility and shows it at once.
    fn set_device_prefs(&mut self, id: String, change: impl FnOnce(&mut DevicePrefs)) {
        change(self.settings.devices.entry(id).or_default());
        self.settings_dirty = true;
        for d in &mut self.state.devices {
            let p = self.settings.devices.get(&d.id).cloned().unwrap_or_default();
            d.name = p.alias.clone().unwrap_or_else(|| d.original_name.clone());
            d.alias = p.alias;
            d.hidden = p.hidden;
        }
    }

    fn set_mic_boost(&mut self, id: &str, db: f32) -> Result<()> {
        let b = self.device(id)?.boost.clone().ok_or_else(AudioError::no_boost)?;
        let db = db.clamp(b.min, b.max);
        self.backend.set_mic_boost(id, db)?;
        self.patch_device(id, |d| {
            if let Some(b) = d.boost.as_mut() {
                b.db = db;
            }
        });
        Ok(())
    }

    fn set_processing(&mut self, mut p: ProcessingSettings) -> Result<()> {
        p.dsp = p.dsp.clamped();
        p.monitor_level = clamp01(p.monitor_level)?;
        self.settings.processing = p;
        self.settings_dirty = true;
        let params = self.engine_params();
        self.engine.set_params(&params);
        self.engine_state.retry_in = 0;
        if self.reconcile_processing() {
            self.refresh()?;
        }
        self.sync_sources();
        self.state.processing = self.processing_view();
        Ok(())
    }
}
