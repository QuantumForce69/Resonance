use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::{
    model::{Command, HotkeyMode, MicConfig},
    worker::WorkerHandle,
};

pub fn hotkey_action(mode: HotkeyMode, pressed: bool) -> Option<Command> {
    match (mode, pressed) {
        (HotkeyMode::Toggle, true) => Some(Command::ToggleMicMute),
        (HotkeyMode::Toggle, false) => None,
        (HotkeyMode::PushToTalk, p) => Some(Command::SetMicMute { muted: !p }),
        (HotkeyMode::PushToMute, p) => Some(Command::SetMicMute { muted: p }),
    }
}

type Hotkey = (Shortcut, HotkeyMode);

/// The mic hotkey that is registered now.
#[derive(Default)]
pub struct MicHotkey(Mutex<Option<Hotkey>>);

/// Where hotkeys are registered: Windows in production, a list in tests.
trait Registry {
    fn register(&mut self, hotkey: Hotkey) -> Result<(), String>;
    fn unregister(&mut self, shortcut: Shortcut) -> Result<(), String>;
}

impl Registry for &AppHandle {
    fn register(&mut self, (shortcut, mode): Hotkey) -> Result<(), String> {
        let worker = self.state::<WorkerHandle>().inner().clone();
        self.global_shortcut()
            .on_shortcut(shortcut, move |_app, _shortcut, event| {
                if let Some(cmd) = hotkey_action(mode, event.state() == ShortcutState::Pressed) {
                    worker.send(cmd);
                }
            })
            .map_err(|e| e.to_string())
    }

    fn unregister(&mut self, shortcut: Shortcut) -> Result<(), String> {
        self.global_shortcut().unregister(shortcut).map_err(|e| e.to_string())
    }
}

/// Swaps the registered hotkey for `new`. If that fails, the current one keeps working.
fn replace(registry: &mut impl Registry, current: &mut Option<Hotkey>, new: Option<Hotkey>) -> Result<(), String> {
    match (*current, new) {
        // The same keys can't be registered twice, so only here does the old one have to go first.
        (Some(old), Some(new)) if old.0 == new.0 => {
            registry.unregister(old.0)?;
            if let Err(e) = registry.register(new) {
                *current = registry.register(old).is_ok().then_some(old);
                return Err(e);
            }
        }
        (old, new) => {
            if let Some(new) = new {
                registry.register(new)?;
            }
            if let Some(old) = old {
                if let Err(e) = registry.unregister(old.0) {
                    if let Some(new) = new {
                        let _ = registry.unregister(new.0);
                    }
                    return Err(e);
                }
            }
        }
    }
    *current = new;
    Ok(())
}

/// Replaces the registered mic hotkey. Validates by registering; returns a readable error and keeps the current
/// hotkey if the new one can't be used.
pub fn apply(app: &AppHandle, cfg: &MicConfig) -> Result<(), String> {
    let new = match cfg.hotkey.as_deref() {
        Some(hk) => Some((hk.parse::<Shortcut>().map_err(|e| format!("Invalid hotkey \"{hk}\": {e}"))?, cfg.mode)),
        None => None,
    };
    let state = app.state::<MicHotkey>();
    let mut current = state.0.lock().unwrap_or_else(|e| e.into_inner());
    replace(&mut &*app, &mut current, new).map_err(|e| match &cfg.hotkey {
        Some(hk) => format!("Couldn't register \"{hk}\" (is another app using it?): {e}"),
        None => format!("Couldn't clear the hotkey: {e}"),
    })?;
    if new.is_some() && cfg.mode == HotkeyMode::PushToTalk {
        app.state::<WorkerHandle>().send(Command::SetMicMute { muted: true });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows, with some shortcuts already taken by another app.
    #[derive(Default)]
    struct FakeRegistry {
        active: Vec<Hotkey>,
        taken: Vec<Shortcut>,
        stuck: bool,
    }

    impl Registry for FakeRegistry {
        fn register(&mut self, hotkey: Hotkey) -> Result<(), String> {
            if self.taken.contains(&hotkey.0) || self.active.iter().any(|h| h.0 == hotkey.0) {
                return Err("already registered".into());
            }
            self.active.push(hotkey);
            Ok(())
        }

        fn unregister(&mut self, shortcut: Shortcut) -> Result<(), String> {
            let first = self.active.first().is_some_and(|h| h.0 == shortcut);
            if self.stuck && first {
                return Err("stuck".into());
            }
            self.active.retain(|h| h.0 != shortcut);
            Ok(())
        }
    }

    fn hotkey(keys: &str, mode: HotkeyMode) -> Hotkey {
        (keys.parse().unwrap(), mode)
    }

    #[test]
    fn a_hotkey_another_app_uses_leaves_the_current_one_working() {
        let (old, wanted) = (hotkey("Ctrl+Shift+M", HotkeyMode::Toggle), hotkey("Ctrl+Alt+K", HotkeyMode::Toggle));
        let mut windows = FakeRegistry { taken: vec![wanted.0], ..Default::default() };
        let mut current = None;
        replace(&mut windows, &mut current, Some(old)).unwrap();
        assert!(replace(&mut windows, &mut current, Some(wanted)).is_err());
        assert_eq!((windows.active.as_slice(), current), (&[old][..], Some(old)));
    }

    #[test]
    fn a_new_hotkey_replaces_the_current_one() {
        let (old, new) = (hotkey("Ctrl+Shift+M", HotkeyMode::Toggle), hotkey("Ctrl+Alt+K", HotkeyMode::PushToTalk));
        let mut windows = FakeRegistry::default();
        let mut current = None;
        replace(&mut windows, &mut current, Some(old)).unwrap();
        replace(&mut windows, &mut current, Some(new)).unwrap();
        assert_eq!((windows.active.as_slice(), current), (&[new][..], Some(new)));
        let same_keys = (new.0, HotkeyMode::Toggle);
        replace(&mut windows, &mut current, Some(same_keys)).unwrap();
        assert_eq!((windows.active.as_slice(), current), (&[same_keys][..], Some(same_keys)));
        replace(&mut windows, &mut current, None).unwrap();
        assert!(windows.active.is_empty() && current.is_none());
    }

    #[test]
    fn two_hotkeys_are_never_left_registered() {
        let (old, new) = (hotkey("Ctrl+Shift+M", HotkeyMode::Toggle), hotkey("Ctrl+Alt+K", HotkeyMode::Toggle));
        let mut windows = FakeRegistry { stuck: true, ..Default::default() };
        let mut current = None;
        replace(&mut windows, &mut current, Some(old)).unwrap();
        assert!(replace(&mut windows, &mut current, Some(new)).is_err());
        assert_eq!((windows.active.as_slice(), current), (&[old][..], Some(old)));
    }

    #[test]
    fn maps_modes_and_key_states_to_commands() {
        assert_eq!(hotkey_action(HotkeyMode::Toggle, true), Some(Command::ToggleMicMute));
        assert_eq!(hotkey_action(HotkeyMode::Toggle, false), None);
        assert_eq!(hotkey_action(HotkeyMode::PushToTalk, true), Some(Command::SetMicMute { muted: false }));
        assert_eq!(hotkey_action(HotkeyMode::PushToTalk, false), Some(Command::SetMicMute { muted: true }));
        assert_eq!(hotkey_action(HotkeyMode::PushToMute, true), Some(Command::SetMicMute { muted: true }));
        assert_eq!(hotkey_action(HotkeyMode::PushToMute, false), Some(Command::SetMicMute { muted: false }));
    }
}
