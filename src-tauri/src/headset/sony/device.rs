use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use async_trait::async_trait;
use openscq30_lib::connection::ConnectionStatus;
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::{interval_at, timeout, Instant, MissedTickBehavior},
};

use super::{
    link::{Link, LinkError, Pipe},
    protocol::*,
    socket,
};
use crate::{
    error::{AudioError, Result},
    headset::{
        device::{HeadsetConnector, HeadsetDevice},
        model::{
            change_failed, unsupported, AmbientMode, AmbientSound, Battery, Connection, HeadsetCommand, HeadsetModel,
            HeadsetState,
        },
    },
};

const MODEL_NAME: &str = HeadsetModel::Wh1000xm6.label();
const SETUP_TIMEOUT: Duration = Duration::from_secs(15);
/// The headphones announce mode changes themselves; this keeps the battery fresh and notices a dead link.
const BATTERY_EVERY: Duration = Duration::from_secs(120);
const CHANGE_TIMEOUT: Duration = Duration::from_secs(1);

pub struct SonyConnector;

#[async_trait]
impl HeadsetConnector for SonyConnector {
    async fn connect(
        &self,
        _output: Option<HeadsetModel>,
    ) -> std::result::Result<Option<Arc<dyn HeadsetDevice>>, String> {
        let opened = tokio::task::spawn_blocking(|| {
            socket::find_connected(MODEL_NAME).map(|(name, address)| (name, socket::open(address)))
        });
        let Some((name, pipe)) = opened.await.map_err(|e| e.to_string())? else { return Ok(None) };
        let pipe = pipe.map_err(|e| e.to_string())?;
        let device =
            timeout(SETUP_TIMEOUT, SonyDevice::open(name, pipe)).await.map_err(|_| "setup timed out".to_string())??;
        Ok(Some(device))
    }
}

struct Shared {
    state: Mutex<HeadsetState>,
    changes: watch::Sender<()>,
    status: watch::Sender<ConnectionStatus>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, HeadsetState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

type Request = (HeadsetCommand, oneshot::Sender<Result<()>>);

pub struct SonyDevice {
    requests: mpsc::UnboundedSender<Request>,
    shared: Arc<Shared>,
}

impl SonyDevice {
    /// Reads what the headphones are and support, then keeps their state up to date until dropped.
    pub async fn open(name: String, pipe: Pipe) -> std::result::Result<Arc<Self>, String> {
        let mut link = Link::new(pipe);
        let err = |e: LinkError| e.to_string();
        link.request(&Allowed::get_protocol()).await.map_err(err)?;
        let model = parse_text(&link.request(&Allowed::get_model()).await.map_err(err)?);
        if model.as_deref() != Some(MODEL_NAME) {
            return Err(format!("unexpected headphone model {model:?}"));
        }
        let firmware = parse_text(&link.request(&Allowed::get_firmware()).await.map_err(err)?);
        let functions =
            parse_functions(&link.request(&Allowed::get_functions()).await.map_err(err)?).unwrap_or_default();
        tracing::info!("{MODEL_NAME} firmware {firmware:?}, {} features", functions.len());

        let mut state = HeadsetState::with_connection(Connection::Connected);
        state.model = Some(HeadsetModel::Wh1000xm6);
        state.name = Some(name);
        state.firmware = firmware;
        state.can_power_off = functions.contains(&FN_POWER_OFF);
        let shared = Arc::new(Shared {
            state: Mutex::new(state),
            changes: watch::channel(()).0,
            status: watch::channel(ConnectionStatus::Connected).0,
        });
        let mut actor = Actor {
            link,
            shared: shared.clone(),
            noise: None,
            for_ambient: None,
            has_battery: functions.contains(&FN_BATTERY),
        };
        if functions.contains(&FN_NOISE_CONTROL) {
            let reply = actor.link.request(&Allowed::get_noise()).await.map_err(err)?;
            actor.apply(&reply);
        }
        actor.refresh_battery().await.map_err(err)?;

        let (requests, inbox) = mpsc::unbounded_channel();
        tokio::spawn(actor.run(inbox));
        Ok(Arc::new(Self { requests, shared }))
    }
}

#[async_trait]
impl HeadsetDevice for SonyDevice {
    fn state(&self) -> HeadsetState {
        self.shared.state().clone()
    }

    fn watch_for_changes(&self) -> watch::Receiver<()> {
        self.shared.changes.subscribe()
    }

    fn connection_status(&self) -> watch::Receiver<ConnectionStatus> {
        self.shared.status.subscribe()
    }

    async fn execute(&self, cmd: &HeadsetCommand) -> Result<()> {
        let (reply, result) = oneshot::channel();
        self.requests.send((cmd.clone(), reply)).map_err(|_| change_failed(LinkError::Closed))?;
        result.await.map_err(|_| change_failed(LinkError::Closed))?
    }
}

fn ambient_sound(n: &NoiseControl) -> AmbientSound {
    AmbientSound {
        level: n.level,
        max_level: MAX_AMBIENT_LEVEL,
        auto_level: n.auto_level,
        focus_on_voice: n.focus_on_voice,
    }
}

/// Whether the headphones did what was asked. Ambient settings only count in ambient mode.
fn took(now: &NoiseControl, wanted: &NoiseControl) -> bool {
    now.mode == wanted.mode && (now.mode != AmbientMode::Transparency || ambient_sound(now) == ambient_sound(wanted))
}

/// Owns the link: the headphones handle one command at a time.
struct Actor {
    link: Link,
    shared: Arc<Shared>,
    noise: Option<NoiseControl>,
    /// Ambient settings chosen in another mode. The headphones only accept them together with ambient mode.
    for_ambient: Option<NoiseControl>,
    has_battery: bool,
}

impl Actor {
    async fn run(mut self, mut inbox: mpsc::UnboundedReceiver<Request>) {
        let mut battery = interval_at(Instant::now() + BATTERY_EVERY, BATTERY_EVERY);
        battery.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                message = self.link.receive() => match message {
                    Ok(p) => self.apply(&p),
                    Err(_) => break,
                },
                request = inbox.recv() => {
                    let Some((cmd, reply)) = request else { return };
                    match self.execute(&cmd).await {
                        Ok(result) => { let _ = reply.send(result); }
                        Err(e) => {
                            let _ = reply.send(Err(change_failed(e)));
                            break;
                        }
                    }
                }
                _ = battery.tick() => if self.refresh_battery().await.is_err() { break },
            }
        }
        self.shared.status.send_replace(ConnectionStatus::Disconnected);
    }

    async fn refresh_battery(&mut self) -> std::result::Result<(), LinkError> {
        if self.has_battery {
            let reply = self.link.request(&Allowed::get_battery()).await?;
            self.apply(&reply);
        }
        Ok(())
    }

    /// Mirrors a reply or notification into the shared state; anything else is ignored.
    fn apply(&mut self, p: &[u8]) {
        let mut state = self.shared.state();
        if let Some(n) = parse_noise(p) {
            self.noise = Some(n);
            if n.mode == AmbientMode::Transparency {
                self.for_ambient = None;
            }
            state.ambient_mode = Some(n.mode);
            state.ambient = Some(ambient_sound(&self.for_ambient.unwrap_or(n)));
        } else if let Some((level, charging)) = parse_battery(p) {
            state.battery = Some(Battery { level, max: 100, charging });
        } else {
            return;
        }
        drop(state);
        self.shared.changes.send_replace(());
    }

    /// The outer error means the link is dead; the inner one is only about this command.
    async fn execute(&mut self, cmd: &HeadsetCommand) -> std::result::Result<Result<()>, LinkError> {
        if *cmd == HeadsetCommand::PowerOff {
            if !self.shared.state().can_power_off {
                return Ok(Err(unsupported()));
            }
            return match self.link.send(&Allowed::power_off()).await {
                // They may switch off before acknowledging.
                Ok(()) | Err(LinkError::Closed) => Ok(Ok(())),
                Err(e) => Err(e),
            };
        }
        // Start from the newest settings, in case the button on the headphones was just pressed.
        while let Some(p) = self.link.queued() {
            self.apply(&p);
        }
        let Some(now) = self.noise else { return Ok(Err(unsupported())) };
        let mut wanted = NoiseControl { mode: now.mode, ..self.for_ambient.unwrap_or(now) };
        match cmd {
            HeadsetCommand::SetAmbientMode { mode } => wanted.mode = *mode,
            HeadsetCommand::SetAmbientLevel { level } => wanted.level = (*level).clamp(1, MAX_AMBIENT_LEVEL),
            HeadsetCommand::SetAutoAmbient { enabled } => wanted.auto_level = *enabled,
            HeadsetCommand::SetFocusOnVoice { enabled } => wanted.focus_on_voice = *enabled,
            _ => return Ok(Err(unsupported())),
        }
        if wanted.mode != AmbientMode::Transparency && !matches!(cmd, HeadsetCommand::SetAmbientMode { .. }) {
            self.for_ambient = Some(wanted);
            self.shared.state().ambient = Some(ambient_sound(&wanted));
            self.shared.changes.send_replace(());
            return Ok(Ok(()));
        }
        if took(&now, &wanted) {
            return Ok(Ok(()));
        }
        self.link.send(&Allowed::set_noise(&wanted)).await?;
        match self.link.wait_for(&[NOISE_NOTIFY], CHANGE_TIMEOUT).await {
            Ok(p) => self.apply(&p),
            Err(LinkError::NoAnswer) => {}
            Err(e) => return Err(e),
        }
        // No announcement, or one about something else: ask what they're actually doing.
        if !self.noise.is_some_and(|n| took(&n, &wanted)) {
            let reply = self.link.request(&Allowed::get_noise()).await?;
            self.apply(&reply);
        }
        Ok(match self.noise {
            Some(n) if took(&n, &wanted) => Ok(()),
            Some(n) if n.mode == wanted.mode => {
                Err(AudioError::Unavailable("The headphones didn't keep that setting. Try again".into()))
            }
            _ => {
                Err(AudioError::Unavailable("The headphones didn't switch. Try again while you're wearing them".into()))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headset::sony::fake::FakeXm6;

    async fn device() -> (FakeXm6, Arc<SonyDevice>) {
        let (fake, pipe) = FakeXm6::start();
        (fake, SonyDevice::open("WH-1000XM6".into(), pipe).await.unwrap())
    }

    #[tokio::test(start_paused = true)]
    async fn setup_reads_the_whole_state() {
        let (_fake, d) = device().await;
        let s = d.state();
        assert_eq!(s.connection, Connection::Connected);
        assert_eq!(s.model, Some(HeadsetModel::Wh1000xm6));
        assert_eq!(s.firmware.as_deref(), Some("3.1.5"));
        assert_eq!(s.battery, Some(Battery { level: 56, max: 100, charging: Some(false) }));
        assert_eq!(s.ambient_mode, Some(AmbientMode::NoiseCanceling));
        assert_eq!(
            s.ambient,
            Some(AmbientSound { level: 20, max_level: 20, auto_level: false, focus_on_voice: false })
        );
        assert!(s.can_power_off && s.eq.is_none() && s.nc_mode.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn another_sony_model_is_refused() {
        let (fake, pipe) = FakeXm6::start();
        fake.set_model("WH-1000XM5");
        assert!(SonyDevice::open("WH-1000XM6".into(), pipe).await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn each_change_keeps_the_other_settings() {
        let (fake, d) = device().await;
        d.execute(&HeadsetCommand::SetAmbientLevel { level: 7 }).await.unwrap();
        d.execute(&HeadsetCommand::SetFocusOnVoice { enabled: true }).await.unwrap();
        d.execute(&HeadsetCommand::SetAutoAmbient { enabled: true }).await.unwrap();
        assert_eq!(d.state().ambient_mode, Some(AmbientMode::NoiseCanceling));
        assert_eq!(d.state().ambient.unwrap().level, 7);
        d.execute(&HeadsetCommand::SetAmbientMode { mode: AmbientMode::Transparency }).await.unwrap();
        assert_eq!(fake.last_command(), [0x68, 0x19, 0x01, 1, 1, 1, 7, 1, 0]);
        assert_eq!(
            d.state().ambient,
            Some(AmbientSound { level: 7, max_level: 20, auto_level: true, focus_on_voice: true })
        );
        d.execute(&HeadsetCommand::SetAmbientMode { mode: AmbientMode::Normal }).await.unwrap();
        assert_eq!(d.state().ambient_mode, Some(AmbientMode::Normal));
    }

    #[tokio::test(start_paused = true)]
    async fn ambient_settings_wait_through_other_modes() {
        let (fake, d) = device().await;
        d.execute(&HeadsetCommand::SetAmbientLevel { level: 7 }).await.unwrap();
        d.execute(&HeadsetCommand::SetAmbientMode { mode: AmbientMode::Normal }).await.unwrap();
        assert_eq!(d.state().ambient.unwrap().level, 7);
        d.execute(&HeadsetCommand::SetAmbientMode { mode: AmbientMode::Transparency }).await.unwrap();
        assert_eq!(fake.last_command()[6], 7);
        assert_eq!(d.state().ambient.unwrap().level, 7);
    }

    #[tokio::test(start_paused = true)]
    async fn a_setting_the_headphones_dont_keep_is_an_error() {
        let (fake, d) = device().await;
        d.execute(&HeadsetCommand::SetAmbientMode { mode: AmbientMode::Transparency }).await.unwrap();
        fake.refuse_changes();
        assert!(d.execute(&HeadsetCommand::SetFocusOnVoice { enabled: true }).await.is_err());
        assert!(!d.state().ambient.unwrap().focus_on_voice);
    }

    #[tokio::test(start_paused = true)]
    async fn the_button_on_the_headphones_updates_the_state() {
        let (fake, d) = device().await;
        let mut changes = d.watch_for_changes();
        fake.press_button(1, 1);
        changes.changed().await.unwrap();
        assert_eq!(d.state().ambient_mode, Some(AmbientMode::Transparency));
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_change_shows_the_real_mode_and_explains() {
        let (fake, d) = device().await;
        fake.refuse_changes();
        let e = d.execute(&HeadsetCommand::SetAmbientMode { mode: AmbientMode::Transparency }).await.unwrap_err();
        assert!(e.to_string().contains("wearing them"), "{e}");
        assert_eq!(d.state().ambient_mode, Some(AmbientMode::NoiseCanceling));
    }

    #[tokio::test(start_paused = true)]
    async fn the_battery_is_refreshed_while_connected() {
        let (fake, d) = device().await;
        fake.set_battery(55, 1);
        tokio::time::sleep(BATTERY_EVERY + Duration::from_secs(1)).await;
        assert_eq!(d.state().battery, Some(Battery { level: 55, max: 100, charging: Some(true) }));
    }

    #[tokio::test(start_paused = true)]
    async fn power_off_succeeds_and_ends_the_connection() {
        let (fake, d) = device().await;
        let mut status = d.connection_status();
        d.execute(&HeadsetCommand::PowerOff).await.unwrap();
        assert_eq!(fake.last_command(), [0x24, 0x03, 0x01]);
        status.wait_for(|s| *s == ConnectionStatus::Disconnected).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn space_one_commands_are_refused() {
        let (_fake, d) = device().await;
        let e = d.execute(&HeadsetCommand::SetManualNc { level: 3 }).await.unwrap_err();
        assert_eq!(e.code(), "invalid");
    }

    #[tokio::test(start_paused = true)]
    async fn unresponsive_headphones_are_disconnected() {
        let (fake, d) = device().await;
        let mut status = d.connection_status();
        fake.ignore_next(usize::MAX);
        assert!(d.execute(&HeadsetCommand::SetAmbientMode { mode: AmbientMode::Normal }).await.is_err());
        status.wait_for(|s| *s == ConnectionStatus::Disconnected).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_dropped_link_reports_disconnected() {
        let (fake, d) = device().await;
        let mut status = d.connection_status();
        fake.close();
        status.wait_for(|s| *s == ConnectionStatus::Disconnected).await.unwrap();
    }
}
