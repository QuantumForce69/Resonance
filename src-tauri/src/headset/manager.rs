use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use openscq30_lib::connection::ConnectionStatus;
use tokio::{
    sync::{mpsc, oneshot},
    time::Instant,
};

use super::{
    device::{HeadsetConnector, HeadsetDevice},
    model::{unsupported, Connection, HeadsetCommand, HeadsetModel, HeadsetState},
};
use crate::error::{AudioError, Result};

/// How long slider moves are gathered before the newest one is sent.
pub const SLIDER_COALESCE: Duration = Duration::from_millis(100);
/// A write that takes longer than this means the Bluetooth control link has gone stale.
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

fn no_response() -> AudioError {
    AudioError::Unavailable("The headphones didn't respond, reconnecting".into())
}

/// Reconnect delays in seconds: 5, 10, 20, then 30 forever until reset.
#[derive(Debug, Clone)]
pub struct Backoff {
    next: u32,
}

impl Backoff {
    pub const START: u32 = 5;
    pub const CAP: u32 = 30;

    pub fn new() -> Self {
        Self { next: Self::START }
    }

    pub fn next_delay(&mut self) -> u32 {
        let d = self.next;
        self.next = (self.next * 2).min(Self::CAP);
        d
    }

    pub fn reset(&mut self) {
        self.next = Self::START;
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the manager publishes state (a Tauri event in production, a channel in tests).
pub trait HeadsetSink: Send + Sync + 'static {
    fn state(&self, state: &HeadsetState);
    /// Something failed after its command had already been answered.
    fn notice(&self, error: AudioError);
}

enum Msg {
    Command(HeadsetCommand, oneshot::Sender<Result<()>>),
    Get(oneshot::Sender<HeadsetState>),
    /// The Windows output changed.
    Output,
}

type Output = Arc<Mutex<Option<HeadsetModel>>>;

fn lock(output: &Output) -> MutexGuard<'_, Option<HeadsetModel>> {
    output.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Inbox {
    rx: mpsc::UnboundedReceiver<Msg>,
    output: Output,
}

#[derive(Clone)]
pub struct HeadsetHandle {
    tx: mpsc::UnboundedSender<Msg>,
    output: Output,
}

fn stopped() -> AudioError {
    AudioError::Unavailable("Headphone support isn't running".into())
}

fn not_connected() -> AudioError {
    AudioError::Unavailable("The headphones aren't connected".into())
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

/// Runs a command with the stale-link time limit. `None` means it timed out.
async fn write(device: &dyn HeadsetDevice, cmd: &HeadsetCommand) -> Option<Result<()>> {
    tokio::time::timeout(WRITE_TIMEOUT, device.execute(cmd)).await.ok()
}

/// Commands from sliders, which arrive faster than the headphones can take them.
fn from_slider(cmd: &HeadsetCommand) -> bool {
    matches!(cmd, HeadsetCommand::SetEqBands { .. } | HeadsetCommand::SetAmbientLevel { .. })
}

/// Checks a slider command and shows it in `state` right away, so further edits start from it rather than from
/// the device's last reported values.
fn preview(cmd: &HeadsetCommand, state: &mut HeadsetState) -> Result<()> {
    match cmd {
        HeadsetCommand::SetEqBands { values } => {
            let eq = state.eq.as_mut().ok_or_else(unsupported)?;
            eq.values = eq.fit(values)?;
            eq.preset = None;
        }
        HeadsetCommand::SetAmbientLevel { level } => {
            let ambient = state.ambient.as_mut().ok_or_else(unsupported)?;
            ambient.level = (*level).clamp(1, ambient.max_level);
        }
        _ => {}
    }
    Ok(())
}

enum Exit {
    Shutdown,
    Disconnected,
    Retry,
    PoweredOff,
}

/// Runs forever: connect, mirror the device while connected, back off and retry when not.
pub async fn run(connector: Arc<dyn HeadsetConnector>, mut inbox: Inbox, sink: impl HeadsetSink) {
    let mut backoff = Backoff::new();
    // Set by "Power off" until the next connection, so it doesn't look like a lost connection.
    let mut switched_off = false;
    loop {
        let mut state = HeadsetState::with_connection(if switched_off { Connection::SwitchedOff } else { Connection::Connecting });
        sink.state(&state);
        let mut not_found = false;
        // Read directly, because changes that arrived while busy are still queued.
        let mut output = *lock(&inbox.output);
        match connector.connect(output).await {
            Ok(Some(device)) => {
                backoff.reset();
                switched_off = false;
                match connected(device.as_ref(), &mut inbox, &sink, &mut state, &mut output).await {
                    Exit::Shutdown => return,
                    Exit::Retry => continue,
                    Exit::PoweredOff => switched_off = true,
                    Exit::Disconnected => tracing::info!("headphones disconnected"),
                }
            }
            Ok(None) => not_found = true,
            Err(e) => tracing::warn!("couldn't connect to the headphones: {e}"),
        }

        let delay = backoff.next_delay();
        state = HeadsetState::with_connection(if switched_off {
            Connection::SwitchedOff
        } else if not_found {
            Connection::NotFound
        } else {
            Connection::Disconnected { retry_in_secs: delay }
        });
        sink.state(&state);

        let wait = tokio::time::sleep(Duration::from_secs(u64::from(delay)));
        tokio::pin!(wait);
        loop {
            tokio::select! {
                () = &mut wait => break,
                msg = inbox.rx.recv() => match msg {
                    None => return,
                    Some(Msg::Get(reply)) => { let _ = reply.send(state.clone()); }
                    Some(Msg::Output) => {
                        let new = *lock(&inbox.output);
                        // Windows just switched to a headset, so it has probably only now been turned on.
                        if std::mem::replace(&mut output, new) != new && new.is_some() {
                            backoff.reset();
                            break;
                        }
                    }
                    Some(Msg::Command(HeadsetCommand::Retry, reply)) => {
                        backoff.reset();
                        switched_off = false;
                        let _ = reply.send(Ok(()));
                        break;
                    }
                    Some(Msg::Command(_, reply)) => { let _ = reply.send(Err(not_connected())); }
                },
            }
        }
    }
}

async fn connected(
    device: &dyn HeadsetDevice,
    inbox: &mut Inbox,
    sink: &impl HeadsetSink,
    state: &mut HeadsetState,
    output: &mut Option<HeadsetModel>,
) -> Exit {
    let mut changes = device.watch_for_changes();
    let mut status = device.connection_status();
    if *status.borrow() == ConnectionStatus::Disconnected {
        return Exit::Disconnected;
    }
    // Only real changes: a write also arrives as a change notification, and most battery polls find the same level.
    let publish = |state: &mut HeadsetState| {
        let new = device.state();
        if *state != new {
            *state = new;
            sink.state(state);
        }
    };
    publish(state);

    // The newest slider position. One slot is enough: no headset has both sliders.
    let mut pending: Option<HeadsetCommand> = None;
    let flush = tokio::time::sleep(Duration::ZERO);
    tokio::pin!(flush);

    loop {
        tokio::select! {
            changed = changes.changed() => {
                if changed.is_err() {
                    return Exit::Disconnected;
                }
                publish(state);
            }
            changed = status.changed() => {
                if changed.is_err() || *status.borrow() == ConnectionStatus::Disconnected {
                    return Exit::Disconnected;
                }
            }
            () = &mut flush, if pending.is_some() => {
                let Some(cmd) = pending.take() else { continue };
                match write(device, &cmd).await {
                    Some(Ok(())) => {}
                    Some(Err(e)) => {
                        tracing::warn!("couldn't apply {cmd:?}: {e}");
                        sink.notice(e);
                    }
                    None => {
                        tracing::warn!("{cmd:?} timed out; reconnecting");
                        return Exit::Disconnected;
                    }
                }
                publish(state);
            }
            msg = inbox.rx.recv() => match msg {
                None => return Exit::Shutdown,
                Some(Msg::Get(reply)) => { let _ = reply.send(state.clone()); }
                Some(Msg::Output) => {
                    let new = *lock(&inbox.output);
                    // Only a real change counts, or a stand-in for an absent headset would reconnect forever.
                    if std::mem::replace(output, new) != new && new.is_some() && new != state.model {
                        return Exit::Retry;
                    }
                }
                Some(Msg::Command(HeadsetCommand::Retry, reply)) => {
                    let _ = reply.send(Ok(()));
                    return Exit::Retry;
                }
                Some(Msg::Command(cmd, reply)) if from_slider(&cmd) => match preview(&cmd, state) {
                    Err(e) => { let _ = reply.send(Err(e)); }
                    Ok(()) => {
                        if pending.replace(cmd).is_none() {
                            flush.as_mut().reset(Instant::now() + SLIDER_COALESCE);
                        }
                        sink.state(state);
                        let _ = reply.send(Ok(()));
                    }
                },
                Some(Msg::Command(cmd, reply)) => {
                    tracing::info!("headset command {cmd:?}");
                    match write(device, &cmd).await {
                        Some(result) => {
                            let off = result.is_ok() && cmd == HeadsetCommand::PowerOff;
                            let _ = reply.send(result);
                            if off {
                                return Exit::PoweredOff;
                            }
                            publish(state);
                        }
                        None => {
                            tracing::warn!("headset command {cmd:?} timed out; reconnecting");
                            let _ = reply.send(Err(no_response()));
                            return Exit::Disconnected;
                        }
                    }
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use openscq30_lib::settings::{SettingId, Value};

    use super::*;
    use crate::headset::{
        fixtures::{ChanSink, FakeConnector, FakeDevice},
        model::AmbientMode,
    };

    async fn next_matching(
        rx: &mut tokio::sync::mpsc::UnboundedReceiver<HeadsetState>,
        pred: impl Fn(&HeadsetState) -> bool,
    ) -> HeadsetState {
        loop {
            let s = tokio::time::timeout(Duration::from_secs(120), rx.recv()).await.expect("timed out").expect("closed");
            if pred(&s) {
                return s;
            }
        }
    }

    fn start(connector: Arc<FakeConnector>) -> (HeadsetHandle, tokio::sync::mpsc::UnboundedReceiver<HeadsetState>) {
        let (handle, inbox) = HeadsetHandle::channel();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(run(connector, inbox, ChanSink(tx)));
        (handle, rx)
    }

    #[test]
    fn backoff_doubles_to_a_cap_and_resets() {
        let mut b = Backoff::new();
        let seq: Vec<u32> = (0..5).map(|_| b.next_delay()).collect();
        assert_eq!(seq, vec![5, 10, 20, 30, 30]);
        b.reset();
        assert_eq!(b.next_delay(), 5);
    }

    #[tokio::test(start_paused = true)]
    async fn connects_and_publishes_the_device_state() {
        let (handle, mut rx) = start(FakeConnector::new(vec![Ok(Some(FakeDevice::new()))]));
        let s = next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        assert_eq!(s.name.as_deref(), Some("soundcore Space One"));
        assert_eq!(s.ambient_mode, Some(AmbientMode::NoiseCanceling));
        assert_eq!(handle.state().await.unwrap().manual_nc, Some(4));
    }

    #[tokio::test(start_paused = true)]
    async fn not_found_retries_after_the_backoff() {
        let connector = FakeConnector::new(vec![Ok(None), Ok(None)]);
        let (_handle, mut rx) = start(connector.clone());
        next_matching(&mut rx, |s| s.connection == Connection::NotFound).await;
        next_matching(&mut rx, |s| s.connection == Connection::Connecting).await;
        next_matching(&mut rx, |s| s.connection == Connection::NotFound).await;
        assert!(*connector.calls.lock().unwrap() >= 2);
    }

    #[tokio::test(start_paused = true)]
    async fn commands_fail_while_disconnected_and_retry_reconnects_immediately() {
        let device = FakeDevice::new();
        let connector = FakeConnector::new(vec![Err("bluetooth off".into()), Ok(Some(device))]);
        let (handle, mut rx) = start(connector.clone());
        let s = next_matching(&mut rx, |s| matches!(s.connection, Connection::Disconnected { .. })).await;
        assert_eq!(s.connection, Connection::Disconnected { retry_in_secs: 5 });
        let err = handle.command(HeadsetCommand::SetWindNoise { enabled: true }).await.unwrap_err();
        assert_eq!(err.code(), "unavailable");
        handle.command(HeadsetCommand::Retry).await.unwrap();
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        assert_eq!(*connector.calls.lock().unwrap(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn commands_write_to_the_device_and_republish() {
        let device = FakeDevice::new();
        let (handle, mut rx) = start(FakeConnector::new(vec![Ok(Some(device.clone()))]));
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        handle.command(HeadsetCommand::SetAmbientMode { mode: AmbientMode::Transparency }).await.unwrap();
        next_matching(&mut rx, |s| s.ambient_mode == Some(AmbientMode::Transparency)).await;
        assert_eq!(
            device.writes.lock().unwrap().last().unwrap(),
            &vec![(SettingId::AmbientSoundMode, Value::from("Transparency"))]
        );
        let err = handle.command(HeadsetCommand::SetEqPreset { preset: "Nope".into() }).await.unwrap_err();
        assert_eq!(err.code(), "invalid");
    }

    #[tokio::test(start_paused = true)]
    async fn eq_band_edits_are_coalesced() {
        let device = FakeDevice::new();
        let (handle, mut rx) = start(FakeConnector::new(vec![Ok(Some(device.clone()))]));
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        for v in [10, 20, 30] {
            handle.command(HeadsetCommand::SetEqBands { values: vec![v; 8] }).await.unwrap();
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
        let writes = device.writes.lock().unwrap().clone();
        assert_eq!(writes, vec![vec![(SettingId::VolumeAdjustments, Value::I16Vec(vec![30; 8]))]]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_dropped_connection_schedules_a_reconnect() {
        let device = FakeDevice::new();
        let (_handle, mut rx) = start(FakeConnector::new(vec![Ok(Some(device.clone()))]));
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        device.status.send(ConnectionStatus::Disconnected).unwrap();
        let s = next_matching(&mut rx, |s| matches!(s.connection, Connection::Disconnected { .. })).await;
        assert_eq!(s.connection, Connection::Disconnected { retry_in_secs: 5 });
        assert_eq!(s.ambient_mode, None, "stale settings are cleared");
    }

    #[tokio::test(start_paused = true)]
    async fn an_unresponsive_device_times_out_and_reconnects() {
        let device = FakeDevice::new();
        let connector = FakeConnector::new(vec![Ok(Some(device.clone())), Ok(Some(FakeDevice::new()))]);
        let (handle, mut rx) = start(connector.clone());
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        device.hang.store(true, std::sync::atomic::Ordering::SeqCst);
        let err = tokio::time::timeout(
            Duration::from_secs(60),
            handle.command(HeadsetCommand::SetAmbientMode { mode: AmbientMode::Transparency }),
        )
        .await
        .expect("the command must not hang")
        .unwrap_err();
        assert_eq!(err.code(), "unavailable");
        assert!(err.to_string().contains("didn't respond"), "{err}");
        next_matching(&mut rx, |s| matches!(s.connection, Connection::Disconnected { .. })).await;
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        assert_eq!(*connector.calls.lock().unwrap(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn an_unresponsive_eq_write_also_reconnects() {
        let device = FakeDevice::new();
        let (handle, mut rx) = start(FakeConnector::new(vec![Ok(Some(device.clone()))]));
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        device.hang.store(true, std::sync::atomic::Ordering::SeqCst);
        handle.command(HeadsetCommand::SetEqBands { values: vec![5; 8] }).await.unwrap();
        next_matching(&mut rx, |s| matches!(s.connection, Connection::Disconnected { .. })).await;
    }

    #[tokio::test(start_paused = true)]
    async fn powering_off_shows_switched_off_until_they_return() {
        let on = || Ok(Some(FakeDevice::new()));
        let (handle, mut rx) = start(FakeConnector::new(vec![on(), Err("gone".into()), Ok(None), on()]));
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        handle.command(HeadsetCommand::PowerOff).await.unwrap();
        next_matching(&mut rx, |s| s.connection == Connection::SwitchedOff).await;
        loop {
            let s = next_matching(&mut rx, |_| true).await;
            if s.connection == Connection::Connected {
                break;
            }
            assert_eq!(s.connection, Connection::SwitchedOff);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn follows_windows_to_another_headset() {
        let connector = FakeConnector::new(vec![Ok(Some(FakeDevice::new())), Ok(Some(FakeDevice::new()))]);
        let (handle, mut rx) = start(connector.clone());
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        handle.set_output(Some(HeadsetModel::SpaceOne)); // already the connected one
        handle.set_output(None); // speakers: keep controlling the headset
        assert_eq!(handle.state().await.unwrap().connection, Connection::Connected);
        assert_eq!(*connector.calls.lock().unwrap(), 1);
        handle.set_output(Some(HeadsetModel::Wh1000xm6));
        next_matching(&mut rx, |s| s.connection == Connection::Connecting).await;
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        handle.set_output(Some(HeadsetModel::Wh1000xm6)); // repeated: the fake is still a Space One
        assert_eq!(handle.state().await.unwrap().connection, Connection::Connected);
        assert_eq!(*connector.calls.lock().unwrap(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_headset_becoming_the_output_reconnects_at_once() {
        let (handle, mut rx) = start(FakeConnector::new(vec![Ok(None), Ok(Some(FakeDevice::new()))]));
        next_matching(&mut rx, |s| s.connection == Connection::NotFound).await;
        let before = Instant::now();
        handle.set_output(Some(HeadsetModel::SpaceOne));
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        assert!(before.elapsed() < Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn an_ambient_level_needs_a_headset_that_has_one() {
        let (handle, mut rx) = start(FakeConnector::new(vec![Ok(Some(FakeDevice::new()))]));
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        let err = handle.command(HeadsetCommand::SetAmbientLevel { level: 5 }).await.unwrap_err();
        assert_eq!(err.code(), "invalid");
    }

    #[tokio::test(start_paused = true)]
    async fn an_unchanged_state_is_not_published_again() {
        let (handle, mut rx) = start(FakeConnector::new(vec![Ok(Some(FakeDevice::new()))]));
        let s = next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        handle.command(HeadsetCommand::SetAmbientMode { mode: s.ambient_mode.unwrap() }).await.unwrap();
        handle.state().await.unwrap();
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn the_first_attempt_already_knows_the_output() {
        let connector = FakeConnector::new(vec![Ok(Some(FakeDevice::new())), Ok(Some(FakeDevice::new()))]);
        let (handle, inbox) = HeadsetHandle::channel();
        handle.set_output(Some(HeadsetModel::Wh1000xm6));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(run(connector.clone(), inbox, ChanSink(tx)));
        next_matching(&mut rx, |s| s.connection == Connection::Connected).await;
        handle.state().await.unwrap();
        assert_eq!(*connector.calls.lock().unwrap(), 1);
    }

    #[test]
    fn only_a_changed_output_is_passed_on() {
        let (handle, mut inbox) = HeadsetHandle::channel();
        for model in [None, Some(HeadsetModel::Wh1000xm6), Some(HeadsetModel::Wh1000xm6), None] {
            handle.set_output(model);
        }
        assert_eq!(std::iter::from_fn(|| inbox.rx.try_recv().ok()).count(), 2);
    }
}
