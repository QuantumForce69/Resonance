//! Sony's headphone control protocol (MDR v2): frames, replies, and the only commands Resonance can send.
//!
//! Safety: the same command table holds factory reset, firmware update and unpairing. `Allowed` has a private
//! field, so the constructors below are the complete list of what can reach the headphones.

use crate::headset::model::AmbientMode;

const START: u8 = 0x3E;
const END: u8 = 0x3C;
const ESCAPE: u8 = 0x3D;

pub const KIND_ACK: u8 = 0x01;
/// Command table 1, which holds everything Resonance uses.
pub const KIND_COMMAND: u8 = 0x0C;

/// Features the headphones list in their support reply.
pub const FN_BATTERY: u8 = 0x20;
pub const FN_POWER_OFF: u8 = 0x23;
pub const FN_NOISE_CONTROL: u8 = 0x6D;

pub const NOISE_NOTIFY: u8 = 0x69;
pub const MAX_AMBIENT_LEVEL: u8 = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub seq: u8,
    pub payload: Vec<u8>,
}

fn encode(kind: u8, seq: u8, payload: &[u8]) -> Vec<u8> {
    let mut body = vec![kind, seq];
    body.extend((payload.len() as u32).to_be_bytes());
    body.extend(payload);
    body.push(body.iter().fold(0u8, |sum, b| sum.wrapping_add(*b)));
    let mut out = vec![START];
    for b in body {
        if matches!(b, START | END | ESCAPE) {
            out.extend([ESCAPE, b & 0xEF]);
        } else {
            out.push(b);
        }
    }
    out.push(END);
    out
}

/// A data frame as the headphones would send it.
#[cfg(test)]
pub fn encode_data(payload: &[u8]) -> Vec<u8> {
    encode(KIND_COMMAND, 0, payload)
}

pub fn encode_command(seq: u8, command: &Allowed) -> Vec<u8> {
    encode(KIND_COMMAND, seq, &command.0)
}

/// Every received data frame must be acknowledged, or the headphones keep resending it.
pub fn encode_ack(received_seq: u8) -> Vec<u8> {
    encode(KIND_ACK, 1u8.wrapping_sub(received_seq) & 1, &[])
}

/// Splits the byte stream into checked frames. Damaged frames are dropped; the headphones resend them.
#[derive(Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend(bytes);
    }

    pub fn next_frame(&mut self) -> Option<Frame> {
        while let Some(end) = self.buf.iter().position(|b| *b == END) {
            let raw: Vec<u8> = self.buf.drain(..=end).collect();
            // The last start marker before the end: anything earlier is a cut-off frame.
            let Some(start) = raw.iter().rposition(|b| *b == START) else { continue };
            if let Some(frame) = decode(&raw[start + 1..end]) {
                return Some(frame);
            }
            tracing::debug!("dropped a damaged headphone frame");
        }
        None
    }
}

fn decode(raw: &[u8]) -> Option<Frame> {
    let mut body = Vec::with_capacity(raw.len());
    let mut bytes = raw.iter();
    while let Some(b) = bytes.next() {
        body.push(if *b == ESCAPE { *bytes.next()? | 0x10 } else { *b });
    }
    let (sum, body) = body.split_last()?;
    if body.len() < 6 || body.iter().fold(0u8, |s, b| s.wrapping_add(*b)) != *sum {
        return None;
    }
    let len = u32::from_be_bytes(body[2..6].try_into().ok()?) as usize;
    (body.len() - 6 == len).then(|| Frame { kind: body[0], seq: body[1], payload: body[6..].to_vec() })
}

/// A command that is safe to send. Never add factory reset (`F8 09`), firmware update (`30`-`3F`),
/// factory power-off (`24 03 FF`) or link control (`24 07`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowed(Vec<u8>);

impl Allowed {
    pub fn get_protocol() -> Self {
        Self(vec![0x00, 0x00])
    }
    pub fn get_model() -> Self {
        Self(vec![0x04, 0x01])
    }
    pub fn get_firmware() -> Self {
        Self(vec![0x04, 0x02])
    }
    pub fn get_functions() -> Self {
        Self(vec![0x06, 0x00])
    }
    pub fn get_battery() -> Self {
        Self(vec![0x22, 0x00])
    }
    pub fn get_noise() -> Self {
        Self(vec![0x66, 0x19])
    }
    pub fn set_noise(n: &NoiseControl) -> Self {
        Self(vec![
            0x68,
            0x19,
            0x01,
            u8::from(n.mode != AmbientMode::Normal),
            u8::from(n.mode == AmbientMode::Transparency),
            u8::from(n.focus_on_voice),
            n.level.clamp(1, MAX_AMBIENT_LEVEL),
            u8::from(n.auto_level),
            n.sensitivity.min(2),
        ])
    }
    /// The normal power-off, the same as holding the power button.
    pub fn power_off() -> Self {
        Self(vec![0x24, 0x03, 0x01])
    }

    /// How the reply to a "get" command starts. The second byte matters: the model (`04 01`) and firmware (`04 02`)
    /// replies share the first.
    pub fn reply_start(&self) -> [u8; 2] {
        [self.0[0] + 1, self.0[1]]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoiseControl {
    pub mode: AmbientMode,
    pub focus_on_voice: bool,
    pub level: u8,
    pub auto_level: bool,
    /// Auto-level sensitivity. Resonance doesn't offer it, so it's sent back unchanged.
    pub sensitivity: u8,
}

/// A noise-control reply (`67`) or change notification (`69`).
pub fn parse_noise(p: &[u8]) -> Option<NoiseControl> {
    match p {
        [0x67 | NOISE_NOTIFY, 0x19, _, on, ambient, voice, level, auto, sensitivity, ..] => Some(NoiseControl {
            mode: match (on, ambient) {
                (0, _) => AmbientMode::Normal,
                (_, 0) => AmbientMode::NoiseCanceling,
                _ => AmbientMode::Transparency,
            },
            focus_on_voice: *voice == 1,
            level: (*level).clamp(1, MAX_AMBIENT_LEVEL),
            auto_level: *auto == 1,
            sensitivity: *sensitivity,
        }),
        _ => None,
    }
}

/// A battery reply (`23`) or notification (`25`): percent, and whether it's charging if known.
pub fn parse_battery(p: &[u8]) -> Option<(u8, Option<bool>)> {
    match p {
        [0x23 | 0x25, 0x00, level @ 0..=100, charging, ..] => Some((
            *level,
            match charging {
                1 => Some(true),
                0 | 3 => Some(false),
                _ => None,
            },
        )),
        _ => None,
    }
}

/// A device-info reply: `05 <kind> <length> <text>`.
pub fn parse_text(p: &[u8]) -> Option<String> {
    let [0x05, _, len, text @ ..] = p else { return None };
    Some(String::from_utf8_lossy(text.get(..usize::from(*len))?).into_owned())
}

/// The supported-feature ids: `07 00 <count> (<id> <priority>)*`.
pub fn parse_functions(p: &[u8]) -> Option<Vec<u8>> {
    let [0x07, 0x00, count, pairs @ ..] = p else { return None };
    Some(pairs.as_chunks::<2>().0.iter().take(usize::from(*count)).map(|c| c[0]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    const NC: NoiseControl = NoiseControl {
        mode: AmbientMode::NoiseCanceling,
        focus_on_voice: false,
        level: 20,
        auto_level: false,
        sensitivity: 0,
    };

    #[test]
    fn frames_match_the_published_examples() {
        assert_eq!(encode_command(0, &Allowed::get_protocol()), hex("3E 0C 00 00 00 00 02 00 00 0E 3C"));
        assert_eq!(encode_ack(0), hex("3E 01 01 00 00 00 00 02 3C"));
        assert_eq!(encode_ack(1), hex("3E 01 00 00 00 00 00 01 3C"));
    }

    #[test]
    fn marker_bytes_survive_a_round_trip() {
        let payload = vec![0x57, 0x3C, 0x3D, 0x3E, 0x00];
        let wire = encode(KIND_COMMAND, 1, &payload);
        assert_eq!(wire.iter().filter(|b| **b == END).count(), 1);
        let mut d = Decoder::default();
        for b in wire {
            assert_eq!(d.next_frame(), None);
            d.push(&[b]);
        }
        assert_eq!(d.next_frame(), Some(Frame { kind: KIND_COMMAND, seq: 1, payload }));
        assert_eq!(d.next_frame(), None);
    }

    #[test]
    fn damaged_and_cut_off_frames_are_skipped() {
        let good = encode(KIND_COMMAND, 0, &[0x23, 0x00, 0x38, 0x00]);
        let mut bad = good.clone();
        bad[8] ^= 1;
        let mut d = Decoder::default();
        d.push(&bad);
        d.push(&good[..5]);
        d.push(&good);
        assert_eq!(d.next_frame().unwrap().payload, hex("23 00 38 00"));
        assert_eq!(d.next_frame(), None);
    }

    /// Replies read from a WH-1000XM6 on firmware 3.1.5 (2026-12-21).
    #[test]
    fn reads_real_replies() {
        assert_eq!(parse_noise(&hex("67 19 01 01 00 00 14 00 00")), Some(NC));
        assert_eq!(parse_battery(&hex("23 00 38 00")), Some((56, Some(false))));
        assert_eq!(parse_text(&hex("05 02 05 33 2e 31 2e 35")).as_deref(), Some("3.1.5"));
        assert_eq!(parse_text(&hex("05 01 0a 57 48 2d 31 30 30 30 58 4d 36")).as_deref(), Some("WH-1000XM6"));
        let functions = parse_functions(&hex(
            "07 00 2d 10 ff 12 ff 13 ff 14 ff 15 ff 16 ff 17 ff 23 ff 25 38 27 ff 20 ff 57 13 56 ff 6d 0b 71 02 90 ff \
             a1 14 c1 ff c2 ff e2 1d f1 3a fc 0d 69 2c f9 43 d1 3d d3 2b 94 ff 41 31 42 3c 44 ff ff 2f d2 22 19 ff \
             eb 10 e5 11 e6 0e e7 1c fd 2d b6 19 b0 44 b2 45 b8 21 b7 17 34 41 f4 25",
        ))
        .unwrap();
        assert_eq!(functions.len(), 45);
        for f in [FN_BATTERY, FN_POWER_OFF, FN_NOISE_CONTROL] {
            assert!(functions.contains(&f), "{f:#x}");
        }
    }

    #[test]
    fn malformed_replies_are_ignored() {
        for p in ["", "67", "67 19 01 01", "67 17 01 01 00 00 14 00 00", "23 00", "23 00 ff 00", "05 01 0a 57", "07"] {
            let p = hex(p);
            assert!(parse_noise(&p).is_none() && parse_battery(&p).is_none(), "{p:?}");
            assert!(parse_text(&p).is_none() && parse_functions(&p).is_none(), "{p:?}");
        }
    }

    #[test]
    fn noise_commands_carry_every_field() {
        assert_eq!(Allowed::set_noise(&NC).0, hex("68 19 01 01 00 00 14 00 00"));
        let ambient = NoiseControl {
            mode: AmbientMode::Transparency,
            focus_on_voice: true,
            level: 7,
            auto_level: true,
            sensitivity: 2,
        };
        assert_eq!(Allowed::set_noise(&ambient).0, hex("68 19 01 01 01 01 07 01 02"));
        assert_eq!(
            Allowed::set_noise(&NoiseControl { mode: AmbientMode::Normal, ..NC }).0,
            hex("68 19 01 00 00 00 14 00 00")
        );
        assert_eq!(Allowed::set_noise(&NoiseControl { level: 99, sensitivity: 9, ..NC }).0[6..], [20, 0, 2]);
    }

    #[test]
    fn only_harmless_commands_exist() {
        let all = [
            Allowed::get_protocol(),
            Allowed::get_model(),
            Allowed::get_firmware(),
            Allowed::get_functions(),
            Allowed::get_battery(),
            Allowed::get_noise(),
            Allowed::set_noise(&NC),
            Allowed::power_off(),
        ];
        assert_eq!(Allowed::power_off().0, [0x24, 0x03, 0x01], "24 03 FF is the factory power-off");
        for c in &all {
            assert!(matches!(c.0[0], 0x00 | 0x04 | 0x06 | 0x22 | 0x24 | 0x66 | 0x68), "{c:?}");
        }
    }
}
