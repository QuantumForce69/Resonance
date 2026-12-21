use std::sync::Arc;

use async_trait::async_trait;
use openscq30_lib::{
    connection::ConnectionStatus,
    device::OpenSCQ30Device,
    settings::{Setting, SettingId},
};
use tokio::sync::watch;

use super::{
    mapping::{command_values, read_state, SettingSource},
    model::{HeadsetCommand, HeadsetModel, HeadsetState},
};
use crate::error::{AudioError, Result};

/// A connected headset. Implemented once per brand, and by test fakes.
#[async_trait]
pub trait HeadsetDevice: Send + Sync {
    /// The latest known state, with `connection` set to connected.
    fn state(&self) -> HeadsetState;
    fn watch_for_changes(&self) -> watch::Receiver<()>;
    fn connection_status(&self) -> watch::Receiver<ConnectionStatus>;
    async fn execute(&self, cmd: &HeadsetCommand) -> Result<()>;
}

/// Finds and connects to a headset. `Ok(None)` means none is connected to Windows. `output` is the headset
/// Windows plays through, if it's one Resonance can control.
#[async_trait]
pub trait HeadsetConnector: Send + Sync {
    async fn connect(&self, output: Option<HeadsetModel>) -> std::result::Result<Option<Arc<dyn HeadsetDevice>>, String>;
}

/// A Space One, through openscq30-lib.
pub struct LibDevice {
    pub name: String,
    pub device: Arc<dyn OpenSCQ30Device + Send + Sync>,
}

impl SettingSource for LibDevice {
    fn setting(&self, id: &SettingId) -> Option<Setting> {
        self.device.setting(id)
    }
}

#[async_trait]
impl HeadsetDevice for LibDevice {
    fn state(&self) -> HeadsetState {
        read_state(self, &self.name)
    }

    fn watch_for_changes(&self) -> watch::Receiver<()> {
        self.device.watch_for_changes()
    }

    fn connection_status(&self) -> watch::Receiver<ConnectionStatus> {
        self.device.connection_status()
    }

    async fn execute(&self, cmd: &HeadsetCommand) -> Result<()> {
        let values = command_values(cmd, &self.state())?;
        self.device
            .set_setting_values(values)
            .await
            .map_err(|e| AudioError::Unavailable(format!("Couldn't change the headphones: {e}")))
    }
}
