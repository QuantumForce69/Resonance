# Sony WH-1000XM6 support: design

**Goal.** Control the noise modes of the user's Sony WH-1000XM6, see their battery and power them off from Resonance,
next to the existing Soundcore Space One support.

**Decided with the user (2026-12-21):**
- In scope: noise cancelling / ambient sound / off, ambient level, automatic level, focus on voice, battery percentage,
  firmware version, power off with a confirmation.
- Out of scope for now: EQ, Speak-to-Chat, DSEE, multipoint, automatic power-off, Sony models other than the XM6.
- The Space One keeps working as it does today.
- With both headsets connected, Resonance controls the one Windows plays through.
- Profile settings are saved separately for each headset.

## What we know

Read from the user's own headphones on 2026-12-21, without changing anything:

| Fact | Value |
|---|---|
| Firmware | 3.1.5 |
| Service | RFCOMM `956C7B26-D49A-4BA8-B03F-B17D393CB6E2`, classic Bluetooth |
| Connect and full read from the prototype | about 0.25 s; an immediate reconnect also works |
| Battery | `22 00` → `23 00 <percent> <charging>` |
| Noise control | `66 19` → `67 19 01 <on> <ambient> <voice> <level> <auto> <sensitivity>` |
| Ambient level | 1 to 20 |
| Listed features we need | `20` battery, `23` power off, `6D` noise control |

Proven on the same headphones while building, with the user listening:
- Setting noise control: `68 19 01 …`, the same fields as the read. The headphones announce changes with `69 19 …`,
  including presses of the NC/AMB button.
- **Ambient settings only change in ambient mode.** In any other mode the headphones acknowledge the command and announce
  the old values.
- Power off: `24 03 01`.

One project saw noise control report "off" while the headphones lay on a desk, probably because of wear detection.

The protocol was worked out from those projects' documentation (all MIT except headset-studio, GPL-3.0). Our code is
written from scratch.

## Safety

The same command table holds factory reset (`F8 09`), firmware update (`30`–`3F`), a factory power-off (`24 03 FF`) and
unpairing. `F8` is also a harmless setting on older Sony models, which makes copying commands between projects risky.

- Commands are a type, `Allowed`, with a private field. Its constructors are the full list of what Resonance can send:
  six reads, "set noise control" and "normal power off". Sending raw bytes doesn't compile.
- A test pins the exact power-off bytes and the allowed command bytes.
- Resonance checks that the headphones call themselves `WH-1000XM6` before using them, and only offers features they
  list as supported.

## Architecture

```
src-tauri/src/headset/
  model.rs      shared state and commands, plus HeadsetModel
  device.rs     HeadsetDevice (state / changes / status / execute) and HeadsetConnector
  connector.rs  Space One connector, and AnyHeadset, which picks between headsets
  manager.rs    connect, mirror, retry; knows no brand
  mapping.rs    Space One ↔ OpenSCQ30 settings
  sony/
    protocol.rs frames, Allowed, reply parsing (no I/O)
    link.rs     one command at a time: acknowledgements, retries, matching replies
    socket.rs   finds the headset and opens the Bluetooth socket (Winsock)
    device.rs   the HeadsetDevice for the XM6
    fake.rs     a simulated XM6 for tests
```

- **Shared interface.** Today `HeadsetDevice` speaks in the Soundcore library's setting types. It becomes
  `state() -> HeadsetState` and `execute(&HeadsetCommand)`, so each brand translates for itself.
- **Bluetooth.** Two threads per connection, one reading and one writing. Both sleep until there's data, so an idle link
  costs nothing. Dropping the connection ends both.
- **Changes.** Every noise-control write carries all the fields, starting from the newest known values, so changing one
  setting never resets another. After a write, Resonance waits up to 1 s for the headphones' announcement and otherwise
  asks for the current state. The UI always shows what the headphones report. If they stay in another mode, a notice
  says: `The headphones didn't switch. Try again while you're wearing them`.
- **Ambient settings in other modes.** Level, automatic level and focus on voice chosen outside ambient mode (by a
  profile, for example) are held and sent together with the next switch to ambient mode from Resonance. A setting the
  headphones don't keep shows `The headphones didn't keep that setting. Try again`.
- **Battery.** Read on connect and every 2 minutes. This also notices a dead link.
- **Sliders.** EQ faders and the ambient level share one rule: positions are gathered for 100 ms and the newest is sent.

## Choosing the headset

- The audio worker already knows the default output. On every state update it tells the headset manager which supported
  headset that is, judged from the Windows name (`Headphones (WH-1000XM6)`). Resonance aliases are ignored.
- When the default output changes to another supported headset, the manager reconnects to it. Switching to speakers
  changes nothing.
- The headset Windows plays through is tried first. If it isn't connected at all, the other one is used. If it's connected
  but busy, Resonance keeps retrying it and doesn't swap to the other.
- While waiting to retry, a headset becoming the default output triggers an immediate attempt.

## Power off

- Headphones page → **Power off** → `You'll have to turn them back on by hand.` → **Power off now** / **Cancel**.
- Afterwards the page and flyout show `Switched off. Turn them back on to reconnect`, not a connection error, until a
  headset connects again. Resonance keeps checking in the background with the usual 5 to 30 s steps.
- It isn't offered in the tray flyout or for the Space One, which has no such command.

## UI

| | Space One | WH-1000XM6 |
|---|---|---|
| Modes | Noise cancelling / Transparency / Normal | Noise cancelling / Ambient sound / Off |
| In noise cancelling | Strength and level | nothing more to set |
| In ambient mode | Strength 1–5 | Level 1–20, **Adjust automatically**, **Focus on voice** |
| Wind noise, EQ, serial number | yes | hidden |
| Battery | `4 of 5` | `56%` |
| Power off | – | yes |

- The gauge keeps five cells for both. A percentage is rounded up to the next cell, and the flyout shows the number.
- The level slider is disabled while **Adjust automatically** is on.

## Profiles

- `parts.headphones` becomes a list with at most one entry per model. Existing profiles (one object, or null) load as
  before and count as Space One settings.
- **Update** replaces only the connected headset's entry and keeps the other.
- Applying a profile uses the entry for the connected model. If there is none, a notice says
  `This profile has no WH-1000XM6 settings. To add them, set up the headphones and choose Update`.
- Once 0.4 has saved the settings file, 0.3 can't read profiles with headphone settings, so going back to 0.3 needs a copy
  of `settings.json` from before the update.

## Known limits

- **Sound Connect on the phone.** The headphones reportedly accept one control connection at a time, and Resonance holds
  it while connected, as it does for the Space One. The phone app may not connect until Resonance is quit. This is
  checked in the final test and documented in the README.
- **LE Audio.** Only classic Bluetooth is supported and tested.
- **Renamed headphones.** They're recognised by `WH-1000XM6` in their Windows name.

## Testing

- Unit tests run against the simulated XM6, which answers with the bytes read from the real one.
- `tests/xm6_hw.rs` steps through every mode on the real headphones and restores the starting settings. Button presses
  and power-off are separate tests. These run **before** any UI work, because they settle what's still unproven.
- The manual checklist gets a WH-1000XM6 section, and the Space One section is run again.
