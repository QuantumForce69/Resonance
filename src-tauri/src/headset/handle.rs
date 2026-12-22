//! How the rest of Resonance talks to the headphone manager.

use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::{mpsc, oneshot};

use super::model::{HeadsetCommand, HeadsetModel, HeadsetState};
use crate::error::{AudioError, Result};

pub(super) enum Msg {
    Command(HeadsetCommand, oneshot::Sender<Result<()>>),
    Get(oneshot::Sender<HeadsetState>),
    /// The Windows output changed.
    Output,
}

pub(super) type Output = Arc<Mutex<Option<HeadsetModel>>>;

pub(super) fn lock(output: &Output) -> MutexGuard<'_, Option<HeadsetModel>> {
    output.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Inbox {
    pub(super) rx: mpsc::UnboundedReceiver<Msg>,
    pub(super) output: Output,
}

#[derive(Clone)]
pub struct HeadsetHandle {
    pub(super) tx: mpsc::UnboundedSender<Msg>,
    pub(super) output: Output,
}

fn stopped() -> AudioError {
    AudioError::Unavailable("Headphone support isn't running".into())
}

impl HeadsetHandle {
    pub fn channel() -> (Self, Inbox) {
        let (tx, rx) = mpsc::unbounded_channel();
        let output = Output::default();
        (Self { tx, output: output.clone() }, Inbox { rx, output })
    }

    pub async fn command(&self, cmd: HeadsetCommand) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        self.tx.send(Msg::Command(cmd, tx)).map_err(|_| stopped())?;
        rx.await.map_err(|_| stopped())?
    }

    pub async fn state(&self) -> Result<HeadsetState> {
        let (tx, rx) = oneshot::channel();
        self.tx.send(Msg::Get(tx)).map_err(|_| stopped())?;
        rx.await.map_err(|_| stopped())
    }

    /// Tells the manager which supported headset Windows now plays through, if any. Called on every audio update, so
    /// only changes are passed on.
    pub fn set_output(&self, model: Option<HeadsetModel>) {
        if std::mem::replace(&mut *lock(&self.output), model) != model {
            let _ = self.tx.send(Msg::Output);
        }
    }
}
