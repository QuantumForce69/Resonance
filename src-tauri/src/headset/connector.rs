use std::{path::PathBuf, sync::Arc};

use async_trait::async_trait;
use openscq30_lib::{storage::PairedDevice, DeviceModel, OpenSCQ30Session};

use super::{
    device::{HeadsetConnector, HeadsetDevice, LibDevice},
    model::HeadsetModel,
};

const MODEL: DeviceModel = DeviceModel::SoundcoreA3035;

/// Connects through openscq30-lib: find a connected Space One, register it with the library's own store if needed,
/// and connect. `demo` uses the library's simulated device.
pub struct LibConnector {
    session: OpenSCQ30Session,
    demo: bool,
}

impl LibConnector {
    pub async fn open(db_path: PathBuf, demo: bool) -> Result<Self, String> {
        if let Some(dir) = db_path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let session = match OpenSCQ30Session::new(db_path.clone()).await {
            Ok(s) => s,
            Err(e) => {
                match crate::paths::quarantine(&db_path) {
                    Ok(backup) => tracing::warn!("headset database unusable ({e}); moved to {}", backup.display()),
                    Err(moving) => tracing::warn!("headset database unusable ({e}) and couldn't be moved: {moving}"),
                }
                OpenSCQ30Session::new(db_path).await.map_err(|e| e.to_string())?
            }
        };
        Ok(Self { session, demo })
    }
}

/// The library lists every connected Bluetooth device, so without this check it could write Soundcore commands to
/// something else, such as the WH-1000XM6.
fn is_space_one(name: &str) -> bool {
    HeadsetModel::from_output(name) == Some(HeadsetModel::SpaceOne)
}

#[async_trait]
impl HeadsetConnector for LibConnector {
    async fn connect(&self, _output: Option<HeadsetModel>) -> Result<Option<Arc<dyn HeadsetDevice>>, String> {
        let listed = if self.demo {
            self.session.list_demo_devices(MODEL).await
        } else {
            self.session.list_devices(MODEL).await
        }
        .map_err(|e| e.to_string())?;
        let Some(descriptor) = listed.into_iter().find(|d| self.demo || is_space_one(&d.name)) else { return Ok(None) };
        let paired = self.session.paired_devices().await.map_err(|e| e.to_string())?;
        if !paired.iter().any(|p| p.mac_address == descriptor.mac_address && p.model == MODEL) {
            self.session
                .pair(PairedDevice { mac_address: descriptor.mac_address, model: MODEL, is_demo: self.demo })
                .await
                .map_err(|e| e.to_string())?;
        }
        let device = self.session.connect(descriptor.mac_address).await.map_err(|e| e.to_string())?;
        Ok(Some(Arc::new(LibDevice { name: descriptor.name, device })))
    }
}

/// Every supported headset. The one Windows plays through comes first, and isn't swapped for another just because
/// it's busy. Otherwise the first that connects is used.
pub struct AnyHeadset(pub Vec<(HeadsetModel, Arc<dyn HeadsetConnector>)>);

#[async_trait]
impl HeadsetConnector for AnyHeadset {
    async fn connect(&self, output: Option<HeadsetModel>) -> Result<Option<Arc<dyn HeadsetDevice>>, String> {
        let mut order: Vec<_> = self.0.iter().collect();
        order.sort_by_key(|(model, _)| Some(*model) != output); // stable: only moves `output` to the front
        let mut problem = None;
        for (model, connector) in order {
            match connector.connect(output).await {
                Ok(Some(device)) => return Ok(Some(device)),
                Ok(None) => {}
                Err(e) if output == Some(*model) => return Err(format!("{}: {e}", model.label())),
                Err(e) => problem = Some(format!("{}: {e}", model.label())),
            }
        }
        problem.map_or(Ok(None), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headset::fixtures::{FakeConnector, FakeDevice};

    type Answer = Result<Option<Arc<FakeDevice>>, String>;

    /// The result, and how often the Sony and the Space One were tried.
    async fn connect(sony: Answer, space_one: Answer, output: Option<HeadsetModel>) -> (Result<bool, String>, usize, usize) {
        let (sony, space_one) = (FakeConnector::new(vec![sony]), FakeConnector::new(vec![space_one]));
        let any = AnyHeadset(vec![(HeadsetModel::Wh1000xm6, sony.clone()), (HeadsetModel::SpaceOne, space_one.clone())]);
        let result = any.connect(output).await.map(|d| d.is_some());
        let calls = |c: &FakeConnector| *c.calls.lock().unwrap();
        (result, calls(&sony), calls(&space_one))
    }

    fn on() -> Answer {
        Ok(Some(FakeDevice::new()))
    }

    #[test]
    fn only_a_space_one_gets_soundcore_commands() {
        assert!(is_space_one("soundcore Space One"));
        assert!(!is_space_one("WH-1000XM6") && !is_space_one("MX Master 3"));
    }

    #[tokio::test]
    async fn the_headset_windows_plays_through_comes_first() {
        assert_eq!(connect(on(), on(), Some(HeadsetModel::SpaceOne)).await, (Ok(true), 0, 1));
        assert_eq!(connect(on(), on(), Some(HeadsetModel::Wh1000xm6)).await, (Ok(true), 1, 0));
        assert_eq!(connect(on(), on(), None).await, (Ok(true), 1, 0));
    }

    #[tokio::test]
    async fn falls_back_only_when_the_playing_headset_is_absent() {
        let busy = || Err::<Option<Arc<FakeDevice>>, _>("busy".to_string());
        let failed = Err::<bool, _>("WH-1000XM6: busy".to_string());
        assert_eq!(connect(Ok(None), on(), Some(HeadsetModel::Wh1000xm6)).await, (Ok(true), 1, 1));
        assert_eq!(connect(busy(), on(), Some(HeadsetModel::Wh1000xm6)).await, (failed.clone(), 1, 0));
        assert_eq!(connect(busy(), on(), None).await, (Ok(true), 1, 1));
        assert_eq!(connect(busy(), Ok(None), None).await, (failed, 1, 1));
        assert_eq!(connect(Ok(None), Ok(None), None).await, (Ok(false), 1, 1));
    }
}
