//! A simulated WH-1000XM6 for tests: answers with the bytes a real one sent (firmware 3.1.5).

use std::sync::{Arc, Mutex};

use tokio::sync::mpsc::{self, UnboundedSender};

use super::{
    link::Pipe,
    protocol::{encode_ack, Decoder, KIND_ACK},
};

struct Inner {
    out: Option<UnboundedSender<Vec<u8>>>,
    /// Bytes 3..9 of the noise-control message: on, ambient, voice, level, auto, sensitivity.
    noise: [u8; 6],
    battery: [u8; 2],
    model: &'static str,
    commands: Vec<(u8, Vec<u8>)>,
    ignore: usize,
    unacked: usize,
    refuse_changes: bool,
}

#[derive(Clone)]
pub struct FakeXm6(Arc<Mutex<Inner>>);

/// Data frames use the same layout as commands, so tests build them by hand.
fn frame(payload: &[u8]) -> Vec<u8> {
    let mut body = vec![0x0C, 0];
    body.extend((payload.len() as u32).to_be_bytes());
    body.extend(payload);
    body.push(body.iter().fold(0u8, |s, b| s.wrapping_add(*b)));
    let mut out = vec![0x3E];
    for b in body {
        if (0x3C..=0x3E).contains(&b) {
            out.extend([0x3D, b & 0xEF]);
        } else {
            out.push(b);
        }
    }
    out.push(0x3C);
    out
}

impl Inner {
    fn data(&mut self, payload: &[u8]) {
        if let Some(out) = &self.out {
            self.unacked += 1;
            let _ = out.send(frame(payload));
        }
    }

    fn noise_message(&self, id: u8) -> Vec<u8> {
        [&[id, 0x19, 0x01][..], &self.noise].concat()
    }

    fn on_command(&mut self, seq: u8, p: Vec<u8>) {
        self.commands.push((seq, p.clone()));
        if self.ignore > 0 {
            self.ignore -= 1;
            return;
        }
        if let Some(out) = &self.out {
            let _ = out.send(encode_ack(seq));
        }
        match p.as_slice() {
            [0x00, 0x00] => self.data(&[0x01, 0x00, 0x03, 0x00, 0x30, 0x32, 0x00, 0x00]),
            [0x04, 0x01] => self.data(&[&[0x05, 0x01, self.model.len() as u8], self.model.as_bytes()].concat()),
            [0x04, 0x02] => self.data(b"\x05\x02\x053.1.5"),
            [0x06, 0x00] => self.data(&[0x07, 0x00, 0x03, 0x23, 0xFF, 0x20, 0xFF, 0x6D, 0x0B]),
            [0x22, 0x00] => self.data(&[0x23, 0x00, self.battery[0], self.battery[1]]),
            [0x66, 0x19] => self.data(&self.noise_message(0x67)),
            [0x68, 0x19, 0x01, rest @ ..] => {
                if !self.refuse_changes {
                    // Like the real ones, ambient settings only change in ambient mode; otherwise the old ones are announced.
                    let kept = if rest[..2] == [1, 1] { 6 } else { 2 };
                    self.noise[..kept].copy_from_slice(&rest[..kept]);
                    self.data(&self.noise_message(0x69));
                }
            }
            [0x24, 0x03, 0x01] => self.out = None,
            other => panic!("unexpected command {other:02x?}"),
        }
    }
}

impl FakeXm6 {
    /// Noise cancelling on, ambient level 20, battery 56%.
    pub fn start() -> (Self, Pipe) {
        let (to_app, rx) = mpsc::unbounded_channel();
        let (tx, mut from_app) = mpsc::unbounded_channel::<Vec<u8>>();
        let fake = Self(Arc::new(Mutex::new(Inner {
            out: Some(to_app),
            noise: [1, 0, 0, 20, 0, 0],
            battery: [56, 0],
            model: "WH-1000XM6",
            commands: Vec::new(),
            ignore: 0,
            unacked: 0,
            refuse_changes: false,
        })));
        let peer = fake.clone();
        tokio::spawn(async move {
            let mut decoder = Decoder::default();
            while let Some(bytes) = from_app.recv().await {
                decoder.push(&bytes);
                while let Some(f) = decoder.next_frame() {
                    let mut inner = peer.0.lock().unwrap();
                    if f.kind == KIND_ACK {
                        inner.unacked = inner.unacked.saturating_sub(1);
                    } else {
                        inner.on_command(f.seq, f.payload);
                    }
                }
            }
        });
        (fake, Pipe { tx, rx })
    }

    pub fn seqs(&self) -> Vec<u8> {
        self.0.lock().unwrap().commands.iter().map(|c| c.0).collect()
    }
    pub fn last_command(&self) -> Vec<u8> {
        self.0.lock().unwrap().commands.last().unwrap().1.clone()
    }
    pub fn unacked(&self) -> usize {
        self.0.lock().unwrap().unacked
    }
    pub fn ignore_next(&self, n: usize) {
        self.0.lock().unwrap().ignore = n;
    }
    pub fn refuse_changes(&self) {
        self.0.lock().unwrap().refuse_changes = true;
    }
    pub fn set_model(&self, model: &'static str) {
        self.0.lock().unwrap().model = model;
    }
    pub fn close(&self) {
        self.0.lock().unwrap().out = None;
    }
    /// The NC/AMB button on the headphones.
    pub fn press_button(&self, on: u8, ambient: u8) {
        let mut inner = self.0.lock().unwrap();
        inner.noise[0] = on;
        inner.noise[1] = ambient;
        let message = inner.noise_message(0x69);
        inner.data(&message);
    }
    pub fn set_battery(&self, level: u8, charging: u8) {
        self.0.lock().unwrap().battery = [level, charging];
    }
}
