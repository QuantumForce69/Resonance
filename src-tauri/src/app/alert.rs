//! The low battery popup: when to show it, its small window, and the chime.

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

use super::wnd;
use crate::{
    headset::{
        alert::AlertRule,
        model::{HeadsetModel, HeadsetState},
    },
    model::{BatteryAlert, Theme, UiSettings},
};

const LABEL: &str = "alert";
const WIDTH: f64 = 340.0;
const HEIGHT: f64 = 120.0;
/// The page closes itself after about 5 seconds. This is for a page that never loaded.
const GIVE_UP: Duration = Duration::from_secs(15);

/// What the popup shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertView {
    pub name: String,
    pub percent: u8,
    pub theme: Theme,
}

#[derive(Default)]
struct Inner {
    settings: BatteryAlert,
    theme: Theme,
    rule: AlertRule,
    /// The last headset seen, to name in a test alert.
    model: Option<HeadsetModel>,
    view: Option<AlertView>,
    /// How many popups have been asked for, so an old one's time limit leaves a newer one alone.
    shown: u32,
}

#[derive(Default)]
pub struct BatteryAlerts(Mutex<Inner>);

impl BatteryAlerts {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn configure(&self, ui: &UiSettings) {
        let mut inner = self.lock();
        inner.settings = ui.battery_alert;
        inner.theme = ui.theme;
    }

    /// Records a new headset state; true if the popup is due.
    fn due(&self, state: &HeadsetState) -> bool {
        let inner = &mut *self.lock();
        inner.model = state.model.or(inner.model);
        let Some(low) = inner.rule.update(state, &inner.settings) else { return false };
        inner.view = Some(AlertView { name: low.model.label().into(), percent: low.percent, theme: inner.theme });
        true
    }

    fn prepare_test(&self) {
        let inner = &mut *self.lock();
        let name = inner.model.map_or("Your headphones", HeadsetModel::label).into();
        inner.view = Some(AlertView { name, percent: inner.settings.level(), theme: inner.theme });
    }

    pub fn view(&self) -> Option<AlertView> {
        self.lock().view.clone()
    }
}

pub fn on_headset(app: &AppHandle, state: &HeadsetState) {
    if app.state::<BatteryAlerts>().due(state) {
        show(app);
    }
}

/// Shows the popup at the chosen level, whatever the battery is.
pub fn test(app: &AppHandle) {
    app.state::<BatteryAlerts>().prepare_test();
    show(app);
}

fn show(app: &AppHandle) {
    let (chime, shown) = {
        let inner = &mut *app.state::<BatteryAlerts>().inner().lock();
        inner.shown += 1;
        (inner.settings.chime, inner.shown)
    };
    if chime {
        crate::win::chime::play();
    }
    // Creating a window waits for the main thread, so do it away from the caller.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if app.get_webview_window(LABEL).is_some() {
            // Still showing the last one: it reads the new contents and starts over.
            let _ = app.emit_to(LABEL, "battery-alert", ());
        } else {
            open(&app);
        }
        tokio::time::sleep(GIVE_UP).await;
        if app.state::<BatteryAlerts>().lock().shown == shown {
            if let Some(w) = app.get_webview_window(LABEL) {
                let _ = w.close();
            }
        }
    });
}

/// Opens the popup in the bottom right corner of the main screen, without taking focus or clicks.
fn open(app: &AppHandle) {
    let Some(w) = wnd::open_window(app, LABEL) else { return };
    let _ = w.set_ignore_cursor_events(true);
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let (scale, area) = (monitor.scale_factor(), monitor.work_area());
        let (width, height) = ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32);
        let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
        // Flush with the corner of the work area; the page keeps the card away from the edges.
        let x = area.position.x + area.size.width as i32 - width;
        let y = area.position.y + area.size.height as i32 - height;
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headset::model::{Battery, Connection};

    #[test]
    fn shows_the_headset_its_level_and_the_theme() {
        let alerts = BatteryAlerts::default();
        let mut state = HeadsetState::with_connection(Connection::Connected);
        state.model = Some(HeadsetModel::Wh1000xm6);
        state.battery = Some(Battery { level: 18, max: 100, charging: Some(false) });
        assert!(!alerts.due(&state), "off by default");
        let battery_alert = BatteryAlert { enabled: true, ..Default::default() };
        alerts.configure(&UiSettings { theme: Theme::Light, battery_alert, ..Default::default() });
        assert!(alerts.due(&state));
        assert_eq!(alerts.view(), Some(AlertView { name: "WH-1000XM6".into(), percent: 18, theme: Theme::Light }));
        assert!(!alerts.due(&state));
    }

    #[test]
    fn a_test_uses_the_chosen_level_and_leaves_the_real_alert_alone() {
        let alerts = BatteryAlerts::default();
        alerts.configure(&UiSettings { battery_alert: BatteryAlert { enabled: true, percent: 30, chime: false }, ..Default::default() });
        alerts.prepare_test();
        assert_eq!(alerts.view(), Some(AlertView { name: "Your headphones".into(), percent: 30, theme: Theme::System }));
        let mut state = HeadsetState::with_connection(Connection::Connected);
        state.model = Some(HeadsetModel::SpaceOne);
        state.battery = Some(Battery { level: 1, max: 5, charging: None });
        assert!(alerts.due(&state));
        alerts.prepare_test();
        assert_eq!(alerts.view().unwrap().name, "Space One");
    }
}
