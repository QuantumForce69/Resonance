# Low Battery Alert Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Steam-style popup in the bottom right of the screen when the headphones reach a battery level the user chose.

**Architecture:** A small rule in `headset/alert.rs` watches every headset state and says when an alert is due.
`app/alert.rs` then opens a click-through window that never takes focus, and the page inside it closes it after 5.5
seconds. The settings live in the existing `UiSettings`.

**Tech Stack:** Rust (Tauri 2, windows-rs 0.62), React 19 + TypeScript + Vitest. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-22-low-battery-alert-design.md`

## Global Constraints

- Use `npm.cmd`/`npx.cmd`. Never run `cargo test --release` in `src-tauri`.
- Keep each file's line endings: `model.rs`, `app/mod.rs`, `HeadphonesView.tsx` and `README.md` are CRLF. Before each
  commit, `git diff --stat` and `git diff --stat --ignore-cr-at-eol` must agree.
- Level: 5 to 50% in steps of 5, default 20. The alert and the chime are both off by default.
- The popup must never take focus or clicks, and its window must not outlive the alert.
- Copy is exactly as written here.
- Work on branch `feat/battery-alert`. Commits end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- Quit the installed Resonance before running a build, and start it again promptly.

**Verification status:** all the code below was built together in a scratch copy while planning. 222 Rust and 148
frontend tests passed, and clippy, tsc and the frontend build were clean. The popup was also run by itself on the user's
PC: flush in the corner, 0 focus changes, click-through set, and its window gone about 5.6 seconds after it appeared.
**Not yet checked:** the chime by ear, the settings controls on screen, the light theme, a real low reading, and a game.

---

### Task 1: The setting and the alert rule

**Files:** Create `src-tauri/src/headset/alert.rs`. Modify `src-tauri/src/model.rs`, `src-tauri/src/headset/mod.rs`.

**Produces:** `BatteryAlert { enabled: bool, percent: u8, chime: bool }` with `level() -> u8`;
`UiSettings.battery_alert`; `AlertRule::update(&mut self, &HeadsetState, &BatteryAlert) -> Option<LowBattery>`;
`LowBattery { model: HeadsetModel, percent: u8 }`.

- [ ] **Step 1: Add the setting and the module**

````diff
--- a/src-tauri/src/headset/mod.rs
+++ b/src-tauri/src/headset/mod.rs
@@ -1,2 +1,3 @@
+pub mod alert;
 pub mod connector;
 pub mod device;
--- a/src-tauri/src/model.rs
+++ b/src-tauri/src/model.rs
@@ -148,4 +148,27 @@ pub enum Theme {
 }
 
+/// The low battery popup.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(rename_all = "camelCase", default)]
+pub struct BatteryAlert {
+    pub enabled: bool,
+    /// Alert at this battery percentage; use `level()`.
+    pub percent: u8,
+    pub chime: bool,
+}
+
+impl BatteryAlert {
+    /// The chosen percentage, kept within what the slider offers.
+    pub fn level(&self) -> u8 {
+        self.percent.clamp(5, 50)
+    }
+}
+
+impl Default for BatteryAlert {
+    fn default() -> Self {
+        Self { enabled: false, percent: 20, chime: false }
+    }
+}
+
 #[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
 #[serde(rename_all = "camelCase", default)]
@@ -157,4 +180,5 @@ pub struct UiSettings {
     /// Restart audio automatically when a device Resonance was using comes back after disconnecting.
     pub auto_restart_audio: bool,
+    pub battery_alert: BatteryAlert,
 }
````

- [ ] **Step 2: Write the rule's tests, then the rule**

Start with the `tests` module and an `update` that returns `None`, and run `cargo test --lib headset::alert` in
`src-tauri`. Six of the seven tests fail; the unknown-battery one already holds. Then complete it.

Create `src-tauri/src/headset/alert.rs`:

````rust
//! Decides when a low battery is worth a popup: once per charge, never while charging.

use super::model::{Connection, HeadsetModel, HeadsetState};
use crate::model::BatteryAlert;

/// How far above the alert level (percentage points) counts as recharged, so a wavering reading can't alert twice.
/// Headphones that report in bigger steps count as recharged one step up.
const RECHARGED_MARGIN: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowBattery {
    pub model: HeadsetModel,
    pub percent: u8,
}

/// Remembers which headsets have had their alert since they were last charged.
#[derive(Default)]
pub struct AlertRule {
    alerted: Vec<HeadsetModel>,
}

impl AlertRule {
    /// Call with every new headset state. Returns an alert when one is due.
    pub fn update(&mut self, state: &HeadsetState, settings: &BatteryAlert) -> Option<LowBattery> {
        if !settings.enabled {
            // Turning the alert back on starts fresh.
            self.alerted.clear();
            return None;
        }
        let (Connection::Connected, Some(model), Some(battery)) = (&state.connection, state.model, state.battery.as_ref()) else {
            return None;
        };
        let (level, max) = (u32::from(battery.level), u32::from(battery.max).max(1));
        // Rounded up to a step the headphones can report: 15% on a five-step battery means its lowest step.
        let mark = (u32::from(settings.level()) * max).div_ceil(100);
        if battery.charging == Some(true) || level > mark + RECHARGED_MARGIN * max / 100 {
            self.alerted.retain(|m| *m != model);
            return None;
        }
        if level > mark || self.alerted.contains(&model) {
            return None;
        }
        self.alerted.push(model);
        Some(LowBattery { model, percent: (level * 100 / max) as u8 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headset::model::Battery;

    fn at(percent: u8) -> BatteryAlert {
        BatteryAlert { enabled: true, percent, chime: false }
    }

    fn state(model: HeadsetModel, level: u8, max: u8, charging: Option<bool>) -> HeadsetState {
        let mut s = HeadsetState::with_connection(Connection::Connected);
        s.model = Some(model);
        s.battery = Some(Battery { level, max, charging });
        s
    }

    fn xm6(level: u8) -> HeadsetState {
        state(HeadsetModel::Wh1000xm6, level, 100, Some(false))
    }

    /// Which of these readings, in order, raise an alert.
    fn alerts(settings: &BatteryAlert, states: &[HeadsetState]) -> Vec<Option<u8>> {
        let mut rule = AlertRule::default();
        states.iter().map(|s| rule.update(s, settings).map(|a| a.percent)).collect()
    }

    #[test]
    fn alerts_once_on_reaching_the_level() {
        assert_eq!(alerts(&at(20), &[xm6(21), xm6(20), xm6(20), xm6(19), xm6(5)]), [None, Some(20), None, None, None]);
    }

    #[test]
    fn alerts_when_already_low_on_connecting() {
        let connecting = HeadsetState::with_connection(Connection::Connecting);
        assert_eq!(alerts(&at(20), &[connecting.clone(), xm6(12), connecting, xm6(12)]), [None, Some(12), None, None]);
    }

    #[test]
    fn alerts_again_only_after_a_recharge() {
        assert_eq!(alerts(&at(20), &[xm6(20), xm6(25), xm6(20)]), [Some(20), None, None], "a small wobble isn't a recharge");
        assert_eq!(alerts(&at(20), &[xm6(20), xm6(26), xm6(20)]), [Some(20), None, Some(20)]);
        let charging = state(HeadsetModel::Wh1000xm6, 10, 100, Some(true));
        assert_eq!(alerts(&at(20), &[charging.clone(), xm6(10), charging, xm6(11)]), [None, Some(10), None, Some(11)]);
    }

    #[test]
    fn five_step_batteries_round_the_level_up() {
        let space_one = |level| state(HeadsetModel::SpaceOne, level, 5, None);
        assert_eq!(alerts(&at(15), &[space_one(2), space_one(1), space_one(1)]), [None, Some(20), None]);
        assert_eq!(alerts(&at(25), &[space_one(3), space_one(2), space_one(1), space_one(5), space_one(2)]), [None, Some(40), None, None, Some(40)]);
    }

    #[test]
    fn each_headset_has_its_own_alert() {
        let space_one = state(HeadsetModel::SpaceOne, 1, 5, None);
        assert_eq!(alerts(&at(20), &[xm6(20), space_one.clone(), xm6(20), space_one]), [Some(20), Some(20), None, None]);
    }

    #[test]
    fn off_stays_quiet_and_turning_on_starts_fresh() {
        let mut rule = AlertRule::default();
        assert!(rule.update(&xm6(10), &at(20)).is_some());
        assert!(rule.update(&xm6(10), &BatteryAlert { enabled: false, ..at(20) }).is_none());
        assert!(rule.update(&xm6(10), &at(20)).is_some());
    }

    #[test]
    fn unknown_battery_is_ignored() {
        let mut s = xm6(10);
        s.battery = None;
        assert_eq!(alerts(&at(20), &[s]), [None]);
    }
}
````

- [ ] **Step 3: Run** `cargo test --lib headset::alert`. Expected: 7 passed.

- [ ] **Step 4: Commit**

```powershell
git add src-tauri/src/model.rs src-tauri/src/headset
git commit -m "feat(headset): decide when a low battery needs an alert" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 2: The popup window and the chime

**Files:** Create `src-tauri/src/app/alert.rs`, `src-tauri/src/win/chime.rs`, `scripts/make-chime.mjs`, `src-tauri/sounds/chime.wav`
(generated). Modify `src-tauri/src/app/{commands,mod,sink,wnd}.rs`, `src-tauri/src/win/mod.rs`, `src-tauri/tauri.conf.json`,
`src-tauri/capabilities/default.json`.

**Consumes:** Task 1's types. **Produces:** commands `get_battery_alert` (`{ name, percent, theme }` or null) and
`test_battery_alert`; event `battery-alert`, sent to the `alert` window when its contents change.

- [ ] **Step 1: Make the chime.** Run `node scripts/make-chime.mjs` from the repo root. Expected:
  `src-tauri/sounds/chime.wav`, 39,734 bytes.

Create `scripts/make-chime.mjs`:

````js
// Writes src-tauri/sounds/chime.wav: two soft rising notes, 0.9 s, 22 kHz mono.
// Run from the repo root: node scripts/make-chime.mjs
import { mkdirSync, writeFileSync } from "node:fs";

const RATE = 22050;
const NOTES = [
  { hz: 587.33, at: 0 },
  { hz: 880, at: 0.14 },
];
const total = Math.round(RATE * 0.9);
const wav = Buffer.alloc(44 + total * 2);
wav.write("RIFF", 0);
wav.writeUInt32LE(36 + total * 2, 4);
wav.write("WAVEfmt ", 8);
wav.writeUInt32LE(16, 16);
wav.writeUInt16LE(1, 20);
wav.writeUInt16LE(1, 22);
wav.writeUInt32LE(RATE, 24);
wav.writeUInt32LE(RATE * 2, 28);
wav.writeUInt16LE(2, 32);
wav.writeUInt16LE(16, 34);
wav.write("data", 36);
wav.writeUInt32LE(total * 2, 40);
for (let i = 0; i < total; i++) {
  let s = 0;
  for (const { hz, at } of NOTES) {
    const t = i / RATE - at;
    if (t >= 0) s += Math.min(t / 0.008, 1) * Math.exp(-t * 6) * (Math.sin(2 * Math.PI * hz * t) + 0.2 * Math.sin(4 * Math.PI * hz * t));
  }
  const end = Math.min((total - i) / (RATE * 0.05), 1);
  wav.writeInt16LE(Math.round(s * end * 0.16 * 32767), 44 + i * 2);
}
mkdirSync("src-tauri/sounds", { recursive: true });
writeFileSync("src-tauri/sounds/chime.wav", wav);
````

Create `src-tauri/src/win/chime.rs`:

````rust
//! The soft low battery chime, played by Windows on the default output.

use windows::{
    core::PCWSTR,
    Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
};

static CHIME: &[u8] = include_bytes!("../../sounds/chime.wav");

pub fn play() {
    // SAFETY: SND_MEMORY takes a pointer to a whole WAV file. It's static, so it outlives the playback.
    let started = unsafe { PlaySoundW(PCWSTR(CHIME.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    if !started.as_bool() {
        tracing::warn!("couldn't play the low battery chime");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_chime_is_a_complete_wav_file() {
        let size = u32::from_le_bytes(super::CHIME[4..8].try_into().unwrap()) as usize;
        assert_eq!((&super::CHIME[..4], &super::CHIME[8..12], size + 8), (&b"RIFF"[..], &b"WAVE"[..], super::CHIME.len()));
    }
}
````

- [ ] **Step 2: Add the popup, with its tests**

Create `src-tauri/src/app/alert.rs`:

````rust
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
````

- [ ] **Step 3: Wire it in**

````diff
--- a/src-tauri/capabilities/default.json
+++ b/src-tauri/capabilities/default.json
@@ -3,5 +3,5 @@
   "identifier": "default",
   "description": "Resonance windows",
-  "windows": ["main", "flyout"],
+  "windows": ["main", "flyout", "alert"],
   "permissions": [
     "core:default",
--- a/src-tauri/src/app/commands.rs
+++ b/src-tauri/src/app/commands.rs
@@ -4,5 +4,5 @@ use tauri::{AppHandle, State};
 
 use super::{
-    hotkeys,
+    alert, hotkeys,
     sink::{push_notice, Notices},
     wnd,
@@ -156,2 +156,13 @@ pub async fn restart_audio(worker: State<'_, WorkerHandle>) -> Result<()> {
     worker.command(Command::RestartAudio).await
 }
+
+/// What the low battery popup should show.
+#[tauri::command]
+pub fn get_battery_alert(alerts: State<'_, alert::BatteryAlerts>) -> Option<alert::AlertView> {
+    alerts.view()
+}
+
+#[tauri::command]
+pub fn test_battery_alert(app: AppHandle) {
+    alert::test(&app);
+}
--- a/src-tauri/src/app/mod.rs
+++ b/src-tauri/src/app/mod.rs
@@ -1,2 +1,3 @@
+mod alert;
 mod commands;
 mod control;
@@ -34,6 +35,8 @@ pub fn run() {
         .manage(wnd::VisibleWindows::default())
         .manage(control::MicStatus::default())
+        .manage(alert::BatteryAlerts::default())
         .setup(move |app| {
             let handle = app.handle().clone();
+            app.state::<alert::BatteryAlerts>().configure(&initial.ui);
             // Managed first, so the worker's very first state can tell it which headset Windows plays through.
             let (headset, inbox) = crate::headset::HeadsetHandle::channel();
@@ -96,4 +99,6 @@ pub fn run() {
             commands::headset_command,
             commands::get_headset,
+            commands::get_battery_alert,
+            commands::test_battery_alert,
             commands::open_vb_cable,
             commands::save_profile,
--- a/src-tauri/src/app/sink.rs
+++ b/src-tauri/src/app/sink.rs
@@ -3,5 +3,5 @@ use std::sync::Mutex;
 use tauri::{AppHandle, Emitter, Manager};
 
-use super::{control::MicStatus, tray, wnd::VisibleWindows};
+use super::{alert, control::MicStatus, tray, wnd::VisibleWindows};
 use crate::{
     error::{AudioError, Result},
@@ -40,4 +40,5 @@ impl EventSink for TauriSink {
             headset.set_output(output_headset(&state.devices));
         }
+        self.app.state::<alert::BatteryAlerts>().configure(&state.ui);
         let _ = self.app.emit("state", state);
     }
@@ -82,4 +83,5 @@ impl crate::headset::HeadsetSink for HeadsetEvents {
     fn state(&self, state: &crate::headset::model::HeadsetState) {
         let _ = self.app.emit("headset", state);
+        alert::on_headset(&self.app, state);
     }
 
--- a/src-tauri/src/app/wnd.rs
+++ b/src-tauri/src/app/wnd.rs
@@ -45,5 +45,5 @@ pub fn update_metering(app: &AppHandle) {
 /// The window `label`, creating it from its `tauri.conf.json` entry if it isn't open. Windows are closed
 /// (not hidden) when they leave the screen, so a Resonance sitting in the tray keeps no web engine loaded.
-fn open_window(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
+pub fn open_window(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
     if let Some(w) = app.get_webview_window(label) {
         return Some(w);
--- a/src-tauri/src/win/mod.rs
+++ b/src-tauri/src/win/mod.rs
@@ -1,4 +1,5 @@
 mod backend;
 pub mod boost;
+pub mod chime;
 mod com;
 mod endpoints;
--- a/src-tauri/tauri.conf.json
+++ b/src-tauri/tauri.conf.json
@@ -43,4 +43,22 @@
         "windowEffects": { "effects": ["acrylic"] },
         "additionalBrowserArgs": "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu"
+      },
+      {
+        "label": "alert",
+        "create": false,
+        "title": "Resonance alert",
+        "url": "index.html?view=alert",
+        "width": 340,
+        "height": 120,
+        "decorations": false,
+        "transparent": true,
+        "shadow": false,
+        "visible": false,
+        "resizable": false,
+        "focus": false,
+        "focusable": false,
+        "skipTaskbar": true,
+        "alwaysOnTop": true,
+        "additionalBrowserArgs": "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu"
       }
     ],
````

- [ ] **Step 4: Run** `cargo test --lib` and `cargo clippy --all-targets` in `src-tauri`. Expected: 222 passed, no
  warnings.

- [ ] **Step 5: Commit**

```powershell
git add scripts src-tauri
git commit -m "feat(headset): low battery popup window and chime" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 3: The popup page

**Files:** Create `src/views/BatteryAlertPopup.tsx` and its test. Modify `src/App.tsx`, `src/styles.css`,
`src/lib/{api,theme,types}.ts`, `src/test/fixtures.ts`.

**Consumes:** Task 2's commands and event. **Produces:** `getBatteryAlert()`, `testBatteryAlert()`,
`onBatteryAlert(cb)`; types `BatteryAlert`, `BatteryAlertView`; `useTheme(pref: Theme)`.

- [ ] **Step 1: Add the types, calls, styles and route.** The popup skips `useBootstrap`, so it loads nothing it doesn't
  need.

````diff
--- a/src/App.tsx
+++ b/src/App.tsx
@@ -2,13 +2,18 @@ import { useBootstrap } from "./lib/bootstrap";
 import { useStore } from "./lib/store";
 import { useTheme } from "./lib/theme";
+import { BatteryAlertPopup } from "./views/BatteryAlertPopup";
 import { Flyout } from "./views/Flyout";
 import { MainWindow } from "./views/MainWindow";
 
-const isFlyout = new URLSearchParams(window.location.search).get("view") === "flyout";
+const view = new URLSearchParams(window.location.search).get("view");
 
-export function App() {
+function MixerWindow() {
   useBootstrap();
   const state = useStore((s) => s.state);
-  useTheme(state);
-  return isFlyout ? <Flyout /> : <MainWindow />;
+  useTheme(state?.ui.theme ?? "system");
+  return view === "flyout" ? <Flyout /> : <MainWindow />;
+}
+
+export function App() {
+  return view === "alert" ? <BatteryAlertPopup /> : <MixerWindow />;
 }
--- a/src/lib/api.ts
+++ b/src/lib/api.ts
@@ -1,5 +1,5 @@
 import { invoke } from "@tauri-apps/api/core";
 import { listen, type UnlistenFn } from "@tauri-apps/api/event";
-import type { CmdError, Command, MeterFrame, MicConfig, PartChoice, UiState } from "./types";
+import type { BatteryAlertView, CmdError, Command, MeterFrame, MicConfig, PartChoice, UiState } from "./types";
 
 export const send = (cmd: Command) => invoke<void>("command", { cmd });
@@ -28,3 +28,7 @@ export const onHeadset = (cb: (h: HeadsetState) => void): Promise<UnlistenFn> =>
   listen<HeadsetState>("headset", (e) => cb(e.payload));
 
+export const getBatteryAlert = () => invoke<BatteryAlertView | null>("get_battery_alert");
+export const testBatteryAlert = () => invoke<void>("test_battery_alert");
+export const onBatteryAlert = (cb: () => void): Promise<UnlistenFn> => listen("battery-alert", () => cb());
+
 export const restartAudio = () => invoke<void>("restart_audio");
--- a/src/lib/theme.ts
+++ b/src/lib/theme.ts
@@ -1,10 +1,8 @@
 import { useEffect } from "react";
 import { getCurrentWindow } from "@tauri-apps/api/window";
-import type { UiState } from "./types";
+import type { Theme } from "./types";
 
 /** Applies light/dark (system or forced). The brand violet accent is fixed by design. */
-export function useTheme(state: UiState | null) {
-  const pref = state?.ui.theme ?? "system";
-
+export function useTheme(pref: Theme) {
   useEffect(() => {
     const mq = window.matchMedia("(prefers-color-scheme: dark)");
--- a/src/lib/types.ts
+++ b/src/lib/types.ts
@@ -45,8 +45,22 @@ export interface MicConfig {
 }
 
+export interface BatteryAlert {
+  enabled: boolean;
+  percent: number;
+  chime: boolean;
+}
+
+/** What the low battery popup shows. */
+export interface BatteryAlertView {
+  name: string;
+  percent: number;
+  theme: Theme;
+}
+
 export interface UiSettings {
   theme: Theme;
   startMinimized: boolean;
   autoRestartAudio: boolean;
+  batteryAlert: BatteryAlert;
   onboarded: boolean;
 }
--- a/src/styles.css
+++ b/src/styles.css
@@ -360,5 +360,34 @@ input {
 }
 
+/* ---------- Low battery popup ---------- */
+/* As long as ALERT_MS in BatteryAlertPopup.tsx. */
+.battery-alert {
+  animation: alert-slide 5.5s cubic-bezier(0.2, 0.8, 0.2, 1) both;
+}
+.battery-alert-time {
+  transform-origin: left;
+  animation: alert-time 5.5s linear both;
+}
+@keyframes alert-slide {
+  0%,
+  100% {
+    transform: translateY(calc(100% + 12px));
+  }
+  8%,
+  92% {
+    transform: none;
+  }
+}
+@keyframes alert-time {
+  to {
+    transform: scaleX(0);
+  }
+}
+
 @media (prefers-reduced-motion: reduce) {
+  .battery-alert,
+  .battery-alert-time {
+    animation: none;
+  }
   * {
     transition: none !important;
--- a/src/test/fixtures.ts
+++ b/src/test/fixtures.ts
@@ -72,5 +72,5 @@ export function makeState(p: Partial<UiState> = {}): UiState {
     routingAvailable: true,
     mic: { hotkey: "Ctrl+Shift+M", mode: "toggle" },
-    ui: { theme: "system", startMinimized: false, autoRestartAudio: false, onboarded: true },
+    ui: { theme: "system", startMinimized: false, autoRestartAudio: false, batteryAlert: { enabled: false, percent: 20, chime: false }, onboarded: true },
     processing: makeProcessing(),
     profiles: [],
````

- [ ] **Step 2: Write the test**

Create `src/views/BatteryAlertPopup.test.tsx`:

````tsx
import { act, render, screen } from "@testing-library/react";
import * as api from "../lib/api";
import { ALERT_MS, BatteryAlertPopup } from "./BatteryAlertPopup";

const close = vi.hoisted(() => vi.fn().mockResolvedValue(undefined));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ close, setTheme: () => Promise.resolve() }) }));
vi.mock("../lib/api", () => ({ getBatteryAlert: vi.fn(), onBatteryAlert: vi.fn().mockResolvedValue(() => {}) }));

describe("BatteryAlertPopup", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.clearAllMocks();
    vi.mocked(api.getBatteryAlert).mockResolvedValue({ name: "WH-1000XM6", percent: 20, theme: "light" });
  });
  afterEach(() => vi.useRealTimers());

  it("shows the battery in the chosen theme, then closes its window", async () => {
    await act(async () => void render(<BatteryAlertPopup />));
    expect(screen.getByText("Headphones at 20%")).toBeInTheDocument();
    expect(screen.getByText("WH-1000XM6, time to recharge")).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("light");
    act(() => vi.advanceTimersByTime(ALERT_MS - 1));
    expect(close).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(close).toHaveBeenCalledOnce();
  });

  it("starts over when another alert arrives", async () => {
    await act(async () => void render(<BatteryAlertPopup />));
    act(() => vi.advanceTimersByTime(ALERT_MS - 500));
    vi.mocked(api.getBatteryAlert).mockResolvedValue({ name: "Space One", percent: 40, theme: "dark" });
    await act(async () => vi.mocked(api.onBatteryAlert).mock.calls[0][0]());
    expect(screen.getByText("Headphones at 40%")).toBeInTheDocument();
    act(() => vi.advanceTimersByTime(ALERT_MS - 1));
    expect(close).not.toHaveBeenCalled();
  });
});
````

- [ ] **Step 3: Run** `npx.cmd vitest run src/views/BatteryAlertPopup.test.tsx`. Expected: fails, no such module.

- [ ] **Step 4: Write the page**

Create `src/views/BatteryAlertPopup.tsx`:

````tsx
import { useEffect, useState } from "react";
import { Headphones } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { BatteryGauge } from "../components/BatteryGauge";
import { getBatteryAlert, onBatteryAlert } from "../lib/api";
import { useTheme } from "../lib/theme";
import type { BatteryAlertView } from "../lib/types";

/** How long the popup stays, including sliding in and out. The animations in styles.css last as long. */
export const ALERT_MS = 5500;

/** The low battery popup, alone in its own click-through window. */
export function BatteryAlertPopup() {
  const [shown, setShown] = useState<{ n: number; alert: BatteryAlertView } | null>(null);
  useTheme(shown?.alert.theme ?? "system");

  useEffect(() => {
    // `n` restarts the animations when a new alert arrives while one is showing.
    const load = () =>
      getBatteryAlert()
        .then((alert) => alert && setShown((s) => ({ n: (s?.n ?? 0) + 1, alert })))
        .catch(() => {});
    void load();
    const unlisten = onBatteryAlert(load);
    return () => void unlisten.then((stop) => stop()).catch(() => {});
  }, []);

  useEffect(() => {
    if (!shown) return;
    const timer = setTimeout(() => void getCurrentWindow().close(), ALERT_MS);
    return () => clearTimeout(timer);
  }, [shown]);

  if (!shown) return null;
  const { name, percent } = shown.alert;
  return (
    <div className="flex h-full items-end overflow-hidden p-3">
      <div key={shown.n} role="alert" className="battery-alert relative w-full overflow-hidden rounded-[10px] border border-groove bg-console">
        <div className="flex items-center gap-3.5 px-4 pt-3.5 pb-4">
          <div className="grid h-12 w-12 shrink-0 place-items-center rounded-lg border border-groove bg-[var(--slot)] text-coral">
            <Headphones size={24} aria-hidden />
          </div>
          <div className="min-w-0 flex-1">
            <div className="num text-[15px] font-medium">Headphones at {percent}%</div>
            <div className="mb-1.5 truncate text-[12px] text-fog">{name}, time to recharge</div>
            <BatteryGauge size="sm" battery={{ level: percent, max: 100, charging: null }} />
          </div>
        </div>
        <div className="battery-alert-time absolute bottom-0 left-0 h-0.5 w-full bg-coral" />
      </div>
    </div>
  );
}
````

- [ ] **Step 5: Run** the same test (2 passed) and `npx.cmd tsc --noEmit -p .` (clean).

- [ ] **Step 6: Commit**

```powershell
git add src
git commit -m "feat(ui): low battery popup" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 4: The controls

**Files:** Create `src/components/BatteryAlertSettings.tsx` and its test. Modify `src/lib/headset.ts`,
`src/lib/store.ts`, `src/components/ui.tsx`, `src/views/HeadphonesView.tsx`.

**Consumes:** Task 3's types and `testBatteryAlert()`. **Produces:** `batteryAlertStep(percent, battery) -> number`;
`ToggleRow` shared from `ui.tsx`; `attempt` exported from `store.ts`.

- [ ] **Step 1: Write the test**

Create `src/components/BatteryAlertSettings.test.tsx`:

````tsx
import { act, fireEvent, render, screen } from "@testing-library/react";
import * as api from "../lib/api";
import { useStore } from "../lib/store";
import type { Battery, BatteryAlert } from "../lib/types";
import { makeState } from "../test/fixtures";
import { BatteryAlertSettings } from "./BatteryAlertSettings";

vi.mock("../lib/api", () => ({ send: vi.fn().mockResolvedValue(undefined), testBatteryAlert: vi.fn().mockResolvedValue(undefined) }));

const PERCENT: Battery = { level: 56, max: 100, charging: false };
const STEPS: Battery = { level: 4, max: 5, charging: null };

function show(alert: Partial<BatteryAlert>, battery = PERCENT) {
  const state = makeState();
  state.ui.batteryAlert = { ...state.ui.batteryAlert, ...alert };
  act(() => useStore.setState({ state }));
  render(<BatteryAlertSettings battery={battery} />);
  return (batteryAlert: BatteryAlert) => expect(api.send).toHaveBeenCalledWith({ type: "setUiSettings", ui: { ...state.ui, batteryAlert } });
}

describe("BatteryAlertSettings", () => {
  beforeEach(() => vi.clearAllMocks());

  it("shows only the switch until it's turned on", () => {
    const expectSaved = show({});
    expect(screen.queryByRole("slider")).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Low battery alert" }));
    expectSaved({ enabled: true, percent: 20, chime: false });
  });

  it("moves the level in steps of 5%", () => {
    const expectSaved = show({ enabled: true });
    fireEvent.change(screen.getByRole("slider", { name: "Alert me at" }), { target: { value: "4" } }); // four steps above 5%
    expectSaved({ enabled: true, percent: 25, chime: false });
  });

  it("turns the chime on and shows a test alert", () => {
    const expectSaved = show({ enabled: true });
    fireEvent.click(screen.getByRole("switch", { name: "Play a chime" }));
    expectSaved({ enabled: true, percent: 20, chime: true });
    fireEvent.click(screen.getByRole("button", { name: "Show a test alert" }));
    expect(api.testBatteryAlert).toHaveBeenCalledOnce();
  });

  it("explains when the headphones can only alert at a higher step", () => {
    show({ enabled: true, percent: 15 }, STEPS);
    expect(screen.getByText(/alerted at 20%/)).toBeInTheDocument();
  });

  it("says nothing about steps when the level is exact", () => {
    show({ enabled: true, percent: 15 });
    expect(screen.queryByText(/in steps/)).toBeNull();
  });
});
````

- [ ] **Step 2: Run** `npx.cmd vitest run src/components/BatteryAlertSettings.test.tsx`. Expected: fails, no such module.

- [ ] **Step 3: Write the controls**

Create `src/components/BatteryAlertSettings.tsx`:

````tsx
import { testBatteryAlert } from "../lib/api";
import { batteryAlertStep } from "../lib/headset";
import { attempt, run, useStore } from "../lib/store";
import type { Battery, BatteryAlert } from "../lib/types";
import { Slider } from "./Slider";
import { ToggleRow } from "./ui";

const MIN = 5;
const MAX = 50;
const STEP = 5;
const STEPS = (MAX - MIN) / STEP;

/** The low battery popup's settings, saved with the app settings. */
export function BatteryAlertSettings({ battery }: { battery: Battery | null }) {
  const ui = useStore((s) => s.state?.ui);
  if (!ui) return null;
  const alert = ui.batteryAlert;
  const set = (change: Partial<BatteryAlert>) => run({ type: "setUiSettings", ui: { ...ui, batteryAlert: { ...alert, ...change } } });
  const toPercent = (x: number) => MIN + Math.round(x * STEPS) * STEP;
  const step = batteryAlertStep(alert.percent, battery);

  return (
    <>
      <ToggleRow
        label="Low battery alert"
        hint="Shows a popup when it's time to recharge"
        checked={alert.enabled}
        onChange={(enabled) => set({ enabled })}
      />
      {alert.enabled && (
        <>
          <div>
            <div className="mb-2 flex justify-between text-[13px] text-fog">
              <span>Alert me at</span>
              <span className="num">{alert.percent}%</span>
            </div>
            <Slider
              label="Alert me at"
              className="w-full"
              value={(alert.percent - MIN) / (MAX - MIN)}
              steps={STEPS}
              valueText={(x) => `${toPercent(x)}%`}
              onChange={(x) => set({ percent: toPercent(x) })}
            />
            {step !== alert.percent && (
              <p className="mt-1.5 mb-0 text-[12px] text-fog">These headphones report their battery in steps, so you'll be alerted at {step}%.</p>
            )}
          </div>
          <ToggleRow label="Play a chime" hint="A soft sound with the popup" checked={alert.chime} onChange={(chime) => set({ chime })} />
          <button type="button" className="key self-start" onClick={() => attempt(testBatteryAlert)}>
            Show a test alert
          </button>
        </>
      )}
    </>
  );
}
````

- [ ] **Step 4: Share the helpers and add the controls to the Battery panel**

````diff
--- a/src/components/ui.tsx
+++ b/src/components/ui.tsx
@@ -126,4 +126,17 @@ export function Toggle({
 }
 
+/** A labelled switch in a list of settings. */
+export function ToggleRow({ label, hint, checked, disabled = false, onChange }: { label: string; hint: string; checked: boolean; disabled?: boolean; onChange: (on: boolean) => void }) {
+  return (
+    <div className="flex items-center justify-between gap-4 border-t border-groove pt-5">
+      <div>
+        <div className="font-medium">{label}</div>
+        <div className="mt-0.5 text-[12px] text-fog">{hint}</div>
+      </div>
+      <Toggle label={label} checked={checked} disabled={disabled} onChange={onChange} />
+    </div>
+  );
+}
+
 export function Field({ label, hint, htmlFor, children }: { label: string; hint?: string; htmlFor?: string; children: ReactNode }) {
   return (
--- a/src/lib/headset.ts
+++ b/src/lib/headset.ts
@@ -23,4 +23,10 @@ export function batteryText(b: Battery): string {
 }
 
+/** The level a low battery alert really comes at: headphones that report in steps round it up to their next one. */
+export function batteryAlertStep(percent: number, battery: Battery | null): number {
+  const max = battery?.max ?? 100;
+  return Math.round((Math.ceil((percent * max) / 100) * 100) / max);
+}
+
 export const LEVEL_OPTIONS = [1, 2, 3, 4, 5].map((n) => ({ value: n, label: String(n) }));
 
--- a/src/lib/store.ts
+++ b/src/lib/store.ts
@@ -43,5 +43,6 @@ export function errorMessage(e: unknown): string {
 }
 
-async function attempt(action: () => Promise<unknown>): Promise<boolean> {
+/** Runs an action; failures become toasts. */
+export async function attempt(action: () => Promise<unknown>): Promise<boolean> {
   try {
     await action();
--- a/src/views/HeadphonesView.tsx
+++ b/src/views/HeadphonesView.tsx
@@ -3,9 +3,10 @@ import { LEVEL_OPTIONS, ambientOptions, batteryText, connectionLabel, isConnecte
 import { runHeadset, useStore } from "../lib/store";
 import type { AmbientSound, HeadsetState, NcMode } from "../lib/types";
+import { BatteryAlertSettings } from "../components/BatteryAlertSettings";
 import { BatteryGauge } from "../components/BatteryGauge";
 import { EqFaders } from "../components/EqFaders";
 import { LeverSwitch } from "../components/LeverSwitch";
 import { Slider } from "../components/Slider";
-import { Panel, Segmented, Toggle, ViewHeader } from "../components/ui";
+import { Panel, Segmented, ToggleRow, ViewHeader } from "../components/ui";
 
 const NC_MODES: { value: NcMode; label: string }[] = [
@@ -48,16 +49,4 @@ function NoiseCancelling({ headset, disabled }: { headset: HeadsetState; disable
 }
 
-function ToggleRow({ label, hint, checked, disabled, onChange }: { label: string; hint: string; checked: boolean; disabled: boolean; onChange: (on: boolean) => void }) {
-  return (
-    <div className="flex items-center justify-between gap-4 border-t border-groove pt-5">
-      <div>
-        <div className="font-medium">{label}</div>
-        <div className="mt-0.5 text-[12px] text-fog">{hint}</div>
-      </div>
-      <Toggle label={label} checked={checked} disabled={disabled} onChange={onChange} />
-    </div>
-  );
-}
-
 /** Ambient sound settings of the WH-1000XM6. */
 function Ambient({ ambient, disabled }: { ambient: AmbientSound; disabled: boolean }) {
@@ -192,4 +181,5 @@ export function HeadphonesView() {
           )}
           {connected && headset.canPowerOff && <PowerOff />}
+          <BatteryAlertSettings battery={headset.battery} />
           <dl className="m-0 mt-auto grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 border-t border-groove pt-5 text-[13px]">
             <dt className="text-fog">Firmware</dt>
````

- [ ] **Step 5: Run** `npx.cmd vitest run`, `npx.cmd tsc --noEmit -p .` and `npm.cmd run build`. Expected: 148 passed,
  clean, built.

- [ ] **Step 6: Commit**

```powershell
git add src
git commit -m "feat(ui): low battery alert settings" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 5: Docs, review and the real check

- [ ] **Step 1: Update the docs and commit**

````diff
--- a/README.md
+++ b/README.md
@@ -57,4 +57,5 @@ interface, and it stays out of the way: in the tray it uses about **1 % of one C
 - Sony **WH-1000XM6**: noise cancelling / ambient sound / off, ambient level, automatic level, focus on voice, battery
   percentage and power off.
+- **Low battery alert**: a small popup in the corner of the screen at the level you choose, with an optional chime.
 - With both connected, Resonance controls the one Windows plays through.
 
--- a/docs/testing/phase1-manual-checklist.md
+++ b/docs/testing/phase1-manual-checklist.md
@@ -120,2 +120,16 @@ Wear the headphones, connected to this PC, with Sound Connect closed on the phon
 - [ ] Open Sound Connect on the phone while Resonance is connected. Note whether it can still control the headphones, and
       correct the README if it can.
+
+## Low battery alert
+
+- [ ] Headphones → Battery: **Low battery alert** is off at first. Turning it on shows the slider, the chime switch and
+      the test button. All of them keep their values after quitting and reopening Resonance.
+- [ ] **Show a test alert** slides a popup up in the bottom right of the main screen, above the taskbar. It leaves after
+      about 5 seconds.
+- [ ] While typing in another app, a test alert doesn't interrupt the typing, and clicks go through the popup.
+- [ ] With the chime on, the test alert plays it once at a comfortable volume. Resonance doesn't appear in its own mixer.
+- [ ] The popup follows the light and dark theme.
+- [ ] Set the level just above the current battery. The alert appears by itself at the next battery change, once, with
+      no Resonance window open.
+- [ ] Plugging the headphones in to charge and unplugging them below the level brings the alert again.
+- [ ] The popup shows over a game in borderless mode.
````

```powershell
git add README.md docs/testing
git commit -m "docs: low battery alert" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

- [ ] **Step 2: Review.** Run `/simplify` on the branch, then the `reviewer` agent. Fix what they find and rerun Task 2
  step 4 and Task 4 step 5.

- [ ] **Step 3: Try it with the user.** Ask first, back up `%APPDATA%\Resonance\settings.json`, build with
  `npm.cmd run tauri build`, quit the installed Resonance and run the new build. Go through "Low battery alert" in the
  checklist. For a real alert, set the level just above the XM6's current battery (50% or lower) and wait for the next
  reading.

- [ ] **Step 4: Merge and push** only when the user says it works.
