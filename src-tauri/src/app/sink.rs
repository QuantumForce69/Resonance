use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};

use super::{
    alert,
    control::MicStatus,
    tray,
    wnd::{Style, VisibleWindows},
};
use crate::{
    error::{AudioError, Result},
    headset::{
        model::{HeadsetCommand, HeadsetModel},
        HeadsetHandle,
    },
    model::{Device, Flow, MeterFrame, UiState},
    worker::EventSink,
};

/// Notices raised before any window was listening; drained by `take_notices`.
#[derive(Default)]
pub struct Notices(pub Mutex<Vec<AudioError>>);

pub fn push_notice(app: &AppHandle, error: AudioError) {
    if let Ok(mut n) = app.state::<Notices>().0.lock() {
        n.push(error.clone());
    }
    let _ = app.emit("notice", error);
}

pub struct TauriSink {
    pub app: AppHandle,
}

/// The supported headset Windows plays through, if any. Aliases are ignored: they're only names in Resonance.
fn output_headset(devices: &[Device]) -> Option<HeadsetModel> {
    let output = devices.iter().find(|d| d.flow == Flow::Render && d.default_console)?;
    HeadsetModel::from_output(&output.original_name)
}

impl EventSink for TauriSink {
    fn state(&self, state: &UiState) {
        if let Some(headset) = self.app.try_state::<HeadsetHandle>() {
            headset.set_output(output_headset(&state.devices));
        }
        self.app.state::<alert::BatteryAlerts>().configure(&state.ui);
        self.app.state::<Style>().set(&state.ui);
        let _ = self.app.emit("state", state);
    }

    fn meters(&self, frame: &MeterFrame) {
        let visible = self.app.state::<VisibleWindows>().0.lock().map(|v| v.clone()).unwrap_or_default();
        for label in visible {
            let _ = self.app.emit_to(label, "meters", frame);
        }
    }

    fn mic_muted(&self, muted: bool) {
        self.app.state::<MicStatus>().set(muted);
        let app = self.app.clone();
        let _ = self.app.run_on_main_thread(move || tray::set_mic_muted(&app, muted));
        let _ = self.app.emit("mic-muted", muted);
    }

    fn notice(&self, error: &AudioError) {
        push_notice(&self.app, error.clone());
    }

    fn restarted(&self, result: &Result<()>) {
        // The headphones reconnect even if the audio side couldn't be rebuilt. This runs on the worker thread.
        if let Some(headset) = self.app.try_state::<HeadsetHandle>() {
            let headset = headset.inner().clone();
            tauri::async_runtime::spawn(async move {
                let _ = headset.command(HeadsetCommand::Retry).await;
            });
        }
        if let Err(e) = result {
            push_notice(&self.app, AudioError::Unavailable(format!("Couldn't restart audio: {e}")));
        }
    }
}

pub struct HeadsetEvents {
    pub app: AppHandle,
}

impl crate::headset::HeadsetSink for HeadsetEvents {
    fn state(&self, state: &crate::headset::model::HeadsetState) {
        let _ = self.app.emit("headset", state);
        alert::on_headset(&self.app, state);
    }

    fn notice(&self, error: AudioError) {
        push_notice(&self.app, error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app_state::AppCore, fake::FakeBackend, model::Command, settings::Settings};

    #[test]
    fn finds_the_headset_windows_plays_through() {
        let mut xm6 = FakeBackend::named("xm6", Flow::Render, "Headphones (WH-1000XM6)");
        xm6.default_console = true;
        let other = FakeBackend::named("s1", Flow::Render, "Headphones (soundcore Space One)");
        let mut core =
            AppCore::new(FakeBackend { devices: vec![other, xm6], ..Default::default() }, Settings::default());
        core.refresh().unwrap();
        core.apply(Command::SetDeviceAlias { id: "xm6".into(), alias: Some("My headphones".into()) }).unwrap();
        assert_eq!(output_headset(&core.state().devices), Some(HeadsetModel::Wh1000xm6));
        core.apply(Command::SetDefaultDevice { id: "s1".into(), role: crate::model::Role::Console }).unwrap();
        core.refresh().unwrap();
        assert_eq!(output_headset(&core.state().devices), Some(HeadsetModel::SpaceOne));
        assert_eq!(output_headset(&[]), None);
    }
}
