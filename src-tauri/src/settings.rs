use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{
    engine::{ProcessingSettings, RestoreDefaults},
    model::{MicConfig, UiSettings},
    profile::Profile,
};

pub const SETTINGS_VERSION: u32 = 1;
/// A virus scan or backup can hold the file for a moment, so reading it is tried for up to 2 s.
const READ_TRIES: u32 = 20;
const READ_RETRY: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppPrefs {
    pub volume: f32,
    pub muted: bool,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self { volume: 1.0, muted: false }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DevicePrefs {
    pub alias: Option<String>,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub apps: BTreeMap<String, AppPrefs>,
    pub devices: BTreeMap<String, DevicePrefs>,
    pub mic: MicConfig,
    pub ui: UiSettings,
    pub processing: ProcessingSettings,
    /// Default mics to restore; present while processing has them pointed at VB-Cable.
    pub processing_restore: Option<RestoreDefaults>,
    /// Apps sent into calls: app key → send level (0..1).
    pub call_sends: BTreeMap<String, f32>,
    pub profiles: Vec<Profile>,
    /// The profile applied (or saved) last; highlighted, not re-applied on start-up.
    pub active_profile: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            apps: BTreeMap::new(),
            devices: BTreeMap::new(),
            mic: MicConfig::default(),
            ui: UiSettings::default(),
            processing: ProcessingSettings::default(),
            processing_restore: None,
            call_sends: BTreeMap::new(),
            profiles: Vec::new(),
            active_profile: None,
        }
    }
}

impl Settings {
    /// Loads settings, or the defaults if there are none yet. A corrupt file is renamed to `settings.bad-<unix>.json`.
    /// Fails if a file is there but can't be read (or moved aside), so it must not be overwritten.
    pub fn load(path: &Path) -> io::Result<Settings> {
        let Some(bytes) = read(path)? else { return Ok(Settings::default()) };
        match serde_json::from_slice::<Settings>(&bytes) {
            Ok(s) => Ok(s),
            Err(e) => {
                let backup = crate::paths::quarantine(path)?;
                tracing::warn!("settings file is corrupt ({e}); moved to {}", backup.display());
                Ok(Settings::default())
            }
        }
    }

    /// Writes atomically (temp file + rename), creating the directory if needed.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(io::Error::other)?)?;
        fs::rename(&tmp, path)
    }
}

/// The file's contents, or `None` if there is no file.
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut tries = 1;
    loop {
        match fs::read(path) {
            Ok(bytes) => return Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if tries == READ_TRIES => return Err(e),
            Err(_) => {
                tries += 1;
                thread::sleep(READ_RETRY);
            }
        }
    }
}

/// The settings Resonance started with, and where changes are saved.
pub struct SettingsStore {
    pub initial: Settings,
    /// `None` when the file couldn't be read: saving would replace the user's settings with the defaults.
    path: Option<PathBuf>,
}

impl SettingsStore {
    pub fn open(path: PathBuf) -> Self {
        match Settings::load(&path) {
            Ok(initial) => Self { initial, path: Some(path) },
            Err(e) => {
                tracing::error!("couldn't read settings {}: {e}; changes won't be saved", path.display());
                let mut initial = Settings::default();
                // They have been here before: the first-run setup would look as if everything had been wiped.
                initial.ui.onboarded = true;
                Self { initial, path: None }
            }
        }
    }

    /// Whether changes are saved.
    pub fn saves(&self) -> bool {
        self.path.is_some()
    }

    /// False if the save failed and should be tried again.
    pub fn save(&self, settings: &Settings) -> bool {
        let Some(path) = &self.path else { return true };
        let result = settings.save(path);
        if let Err(e) = &result {
            tracing::error!("couldn't save settings: {e}");
        }
        result.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;
    use crate::model::{HotkeyMode, Look, Theme};

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(&dir.path().join("settings.json")).unwrap();
        assert_eq!(s, Settings::default());
        assert_eq!(s.version, SETTINGS_VERSION);
        assert_eq!(s.mic.hotkey.as_deref(), Some("Ctrl+Shift+M"));
    }

    #[test]
    fn round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("settings.json");
        let mut s = Settings::default();
        s.apps.insert("spotify.exe".into(), AppPrefs { volume: 0.4, muted: true });
        s.devices.insert("dev".into(), DevicePrefs { alias: Some("Desk".into()), hidden: true });
        s.mic.mode = HotkeyMode::PushToMute;
        s.ui.theme = Theme::Light;
        s.ui.look = Look::Clay;
        s.processing.enabled = true;
        s.processing.dsp.gate.threshold_db = -50.0;
        s.processing_restore = Some(RestoreDefaults { console: Some("mic1".into()), comms: None });
        s.call_sends.insert("spotify.exe".into(), 0.5);
        s.profiles.push(Profile { id: "p1".into(), name: "Gaming".into(), parts: Default::default() });
        s.active_profile = Some("p1".into());
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"startMinimized\""));
        assert!(text.contains("\"look\": \"clay\""));
        assert!(text.contains("\"processingRestore\""));
        assert!(text.contains("\"callSends\""));
    }

    #[test]
    fn settings_from_before_looks_open_in_studio() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{ "ui": { "theme": "dark" } }"#).unwrap();
        let s = Settings::load(&path).unwrap();
        assert_eq!((s.ui.theme, s.ui.look), (Theme::Dark, Look::Studio));
    }

    #[test]
    fn corrupt_file_is_backed_up_and_defaults_used() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        let s = Settings::load(&path).unwrap();
        assert_eq!(s, Settings::default());
        assert!(!path.exists());
        let backups: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("settings.bad-"))
            .collect();
        assert_eq!(backups.len(), 1);
    }

    /// Opens the file the way another program would, sharing only `share` with everyone else.
    fn hold(path: &Path, share: u32) -> fs::File {
        fs::OpenOptions::new().read(true).share_mode(share).open(path).unwrap()
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let saved = r#"{"apps":{"a.exe":{"volume":0.2}}}"#;
        fs::write(&path, saved).unwrap();
        let held = hold(&path, 0);
        let store = SettingsStore::open(path.clone());
        drop(held);
        assert!(store.initial.apps.is_empty() && store.initial.ui.onboarded);
        assert!(!store.saves());
        store.save(&store.initial);
        assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    }

    #[test]
    fn a_briefly_held_file_is_read_once_it_is_free() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, r#"{"apps":{"a.exe":{"volume":0.2}}}"#).unwrap();
        let held = hold(&path, 0);
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        let store = SettingsStore::open(path);
        release.join().unwrap();
        assert!(store.saves());
        assert_eq!(store.initial.apps["a.exe"].volume, 0.2);
    }

    #[test]
    fn a_corrupt_file_that_cannot_be_moved_is_never_overwritten() {
        const FILE_SHARE_READ: u32 = 1;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{ not json").unwrap();
        let held = hold(&path, FILE_SHARE_READ);
        let store = SettingsStore::open(path.clone());
        drop(held);
        assert!(!store.saves());
        store.save(&store.initial);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"version":1,"apps":{"a.exe":{"volume":0.2}},"future":true}"#).unwrap();
        let s = Settings::load(&path).unwrap();
        assert_eq!(s.apps["a.exe"], AppPrefs { volume: 0.2, muted: false });
        assert_eq!(s.mic, crate::model::MicConfig::default());
    }
}
