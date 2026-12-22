//! One command at a time over a byte pipe: acknowledgements, retries, and matching replies to requests.

use std::{collections::VecDeque, time::Duration};

use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender},
    time::{timeout, timeout_at, Instant},
};

use super::protocol::{encode_ack, encode_command, Allowed, Decoder, Frame, KIND_ACK, KIND_COMMAND};

const ACK_TIMEOUT: Duration = Duration::from_secs(1);
const ACK_TRIES: u32 = 3;
/// Replies took up to 2 s on real headphones while they were also busy with a phone.
const REPLY_TIMEOUT: Duration = Duration::from_secs(3);

/// Raw bytes to and from the headphones: a Bluetooth socket in production, plain channels in tests.
/// Dropping it closes the connection.
pub struct Pipe {
    pub tx: UnboundedSender<Vec<u8>>,
    pub rx: UnboundedReceiver<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("the headphones closed the connection")]
    Closed,
    #[error("the headphones didn't answer")]
    NoAnswer,
}

pub struct Link {
    pipe: Pipe,
    decoder: Decoder,
    seq: u8,
    queue: VecDeque<Vec<u8>>,
}

impl Link {
    pub fn new(pipe: Pipe) -> Self {
        Self { pipe, decoder: Decoder::default(), seq: 0, queue: VecDeque::new() }
    }

    /// The next frame, acknowledged if it carries data. Safe to cancel: nothing is lost between awaits.
    async fn frame(&mut self) -> Result<Frame, LinkError> {
        loop {
            if let Some(frame) = self.decoder.next_frame() {
                if frame.kind != KIND_ACK {
                    self.pipe.tx.send(encode_ack(frame.seq)).map_err(|_| LinkError::Closed)?;
                }
                return Ok(frame);
            }
            let bytes = self.pipe.rx.recv().await.ok_or(LinkError::Closed)?;
            self.decoder.push(&bytes);
        }
    }

    /// The next message from the headphones, queued or new. Safe to cancel.
    pub async fn receive(&mut self) -> Result<Vec<u8>, LinkError> {
        loop {
            if let Some(p) = self.queued() {
                return Ok(p);
            }
            let frame = self.frame().await?;
            self.keep(frame);
        }
    }

    /// A message that arrived while something else was being waited for.
    pub fn queued(&mut self) -> Option<Vec<u8>> {
        self.queue.pop_front()
    }

    fn keep(&mut self, frame: Frame) {
        if frame.kind == KIND_COMMAND && !frame.payload.is_empty() {
            self.queue.push_back(frame.payload);
        }
    }

    /// Sends a command and waits for its acknowledgement, resending it a few times if needed.
    pub async fn send(&mut self, command: &Allowed) -> Result<(), LinkError> {
        for _ in 0..ACK_TRIES {
            self.pipe.tx.send(encode_command(self.seq, command)).map_err(|_| LinkError::Closed)?;
            let deadline = Instant::now() + ACK_TIMEOUT;
            while let Ok(frame) = timeout_at(deadline, self.frame()).await {
                let frame = frame?;
                if frame.kind == KIND_ACK {
                    if frame.seq != self.seq {
                        self.seq = frame.seq & 1;
                        return Ok(());
                    }
                } else {
                    self.keep(frame);
                }
            }
        }
        Err(LinkError::NoAnswer)
    }

    /// Waits for a message starting with `start`; other messages stay queued.
    pub async fn wait_for(&mut self, start: &[u8], limit: Duration) -> Result<Vec<u8>, LinkError> {
        let search = async {
            loop {
                if let Some(i) = self.queue.iter().position(|p| p.starts_with(start)) {
                    return Ok(self.queue.remove(i).unwrap_or_default());
                }
                let frame = self.frame().await?;
                self.keep(frame);
            }
        };
        timeout(limit, search).await.unwrap_or(Err(LinkError::NoAnswer))
    }

    /// Sends a "get" command and returns its reply.
    pub async fn request(&mut self, command: &Allowed) -> Result<Vec<u8>, LinkError> {
        let start = command.reply_start();
        self.queue.retain(|p| !p.starts_with(&start)); // an answer to an earlier request that had timed out
        self.send(command).await?;
        self.wait_for(&start, REPLY_TIMEOUT).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headset::sony::fake::FakeXm6;

    #[tokio::test(start_paused = true)]
    async fn requests_alternate_the_sequence_and_match_replies() {
        let (fake, pipe) = FakeXm6::start();
        let mut link = Link::new(pipe);
        assert_eq!(link.request(&Allowed::get_battery()).await.unwrap(), [0x23, 0x00, 56, 0x00]);
        assert_eq!(link.request(&Allowed::get_noise()).await.unwrap()[..2], [0x67, 0x19]);
        assert_eq!(link.request(&Allowed::get_battery()).await.unwrap()[2], 56);
        tokio::task::yield_now().await;
        assert_eq!(fake.seqs(), [0, 1, 0]);
        assert_eq!(fake.unacked(), 0, "every reply is acknowledged");
    }

    #[tokio::test(start_paused = true)]
    async fn a_repeated_model_reply_is_not_taken_for_the_firmware() {
        let (fake, pipe) = FakeXm6::start();
        fake.repeat_model();
        let mut link = Link::new(pipe);
        assert_eq!(link.request(&Allowed::get_model()).await.unwrap()[..2], [0x05, 0x01]);
        assert_eq!(link.request(&Allowed::get_firmware()).await.unwrap(), b"\x05\x02\x053.1.5");
    }

    #[tokio::test(start_paused = true)]
    async fn a_lost_command_is_resent_with_the_same_sequence() {
        let (fake, pipe) = FakeXm6::start();
        fake.ignore_next(1);
        let mut link = Link::new(pipe);
        assert!(link.request(&Allowed::get_battery()).await.is_ok());
        assert_eq!(fake.seqs(), [0, 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn silence_and_a_closed_connection_are_errors() {
        let (fake, pipe) = FakeXm6::start();
        fake.ignore_next(100);
        let mut link = Link::new(pipe);
        assert_eq!(link.request(&Allowed::get_battery()).await, Err(LinkError::NoAnswer));
        fake.close();
        assert_eq!(link.receive().await, Err(LinkError::Closed));
    }

    #[tokio::test(start_paused = true)]
    async fn notifications_during_a_request_are_kept() {
        let (fake, pipe) = FakeXm6::start();
        let mut link = Link::new(pipe);
        fake.press_button(0, 0);
        assert!(link.request(&Allowed::get_battery()).await.is_ok());
        assert_eq!(link.receive().await.unwrap()[0], 0x69);
    }
}
