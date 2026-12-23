<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="Resonance logo">

# Resonance

**A modern audio control centre for Windows.** Per-app volume and routing, a studio-grade processed microphone,
a call mix and headphone control, all from one window or the tray.

![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=white)
![Built with Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-CE422B?logo=rust&logoColor=white)
![Licence: GPL-3.0](https://img.shields.io/badge/licence-GPL--3.0-blue)
[![Latest release](https://img.shields.io/github/v/release/QuantumForce69/Resonance)](https://github.com/QuantumForce69/Resonance/releases/latest)

**[⬇ Download for Windows](https://github.com/QuantumForce69/Resonance/releases/latest)**

<img src="docs/images/mixer.png" width="820" alt="The Resonance mixer: a fader, meter, mute and call send for every app playing audio, beside the master output">

</div>

## Why Resonance

Voicemeeter is powerful but feels like a mixing desk from 2005. The Windows volume mixer is friendly but can't
clean up your mic or send music into a Discord call. Resonance does the useful parts of both in a modern
interface, and it stays out of the way: in the tray it uses about **1 % of one CPU core and 15 MB of memory**.

## Features

### 🎚️ Mixer
- A fader, live meter and mute for every app playing sound, plus the master output.
- Send each app to a different output device; the route is remembered and re-applied when the app next plays.
- Set the default playback and recording devices from the **Devices** page.
- **Restart audio** if sound stops or a device goes missing. You'll find it in the tray menu and Settings, or use <kbd>Ctrl</kbd>+<kbd>R</kbd> or
  `resonance.exe -r`. It reconnects every device, app and your headphones, like Voicemeeter's Restart Audio Engine. Optionally it
  restarts audio by itself when a device you're using is plugged back in.

### 🎙️ Processed microphone
<img src="docs/images/processing.png" width="820" alt="The processing panel: noise suppression, noise gate, compressor and limiter, each with a knob, above the call mix and before/after meters">

- **AI noise suppression** (RNNoise) removes fans, keyboards and background hum.
- **Noise gate**, **compressor** and **limiter**, each with a single main knob and an *Advanced* drawer.
- Every app hears the processed mic through the free [VB-Cable](https://vb-audio.com/Cable/) virtual device.
  Resonance switches the Windows default mic for you and switches it back when processing is off.
- **Hear yourself** monitoring, and *before / after* meters so you can see what each stage is doing.
- A global **mute shortcut** (default <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>) that works in fullscreen games,
  in toggle, push-to-talk or push-to-mute mode.

### 📞 Call mix
- Press **Call** on any mixer strip to send that app's sound into your calls (music, a game, a soundboard).
- Each sent app has its own level, and an overall **Apps in call** level.
- **Duck while I talk** lowers the sent apps automatically when you speak.

### 🎧 Headphones
- Soundcore **Space One**: noise cancelling / transparency / normal, EQ presets and a custom 8-band EQ, battery,
  firmware and serial number.
- Sony **WH-1000XM6**: noise cancelling / ambient sound / off, ambient level, automatic level, focus on voice, battery
  percentage and power off.
- **Low battery alert**: a small popup in the corner of the screen at the level you choose, with an optional chime.
- With both connected, Resonance controls the one Windows plays through.

### 🗂️ Profiles
- Save your setup as a profile, choosing which parts it controls: app volumes and routing, mic processing and
  call sends, headphone mode and EQ, default output. Anything you leave out stays as it is when you switch.
- Switch profiles in one click from the app or the tray.

### 🪟 Tray flyout
<img src="docs/images/flyout.png" width="300" align="right" alt="The tray flyout: master output volume, headphone status, mic status and a compact fader for each app">

- Left-click the tray icon for a compact mixer: master volume, mic status, headphones and every app.
- **Start with Windows** (straight into the tray) and a short **first-run setup**.
- Windows only exist while they're open, so the tray costs almost nothing.

<br clear="right">

### 🎨 Three looks
<img src="docs/images/look-clay.png" width="410" alt="The mixer in the Clay look: warm paper colours and a sentence describing what is playing"> <img src="docs/images/look-silver.png" width="410" alt="The mixer in the Silver look, dark: graphite, blue sliders with round knobs and green meters">

- **Studio**, modelled on mixing hardware. **Clay**, warm and plain, which describes the mix in words. **Silver**, clean and bright.
- Each has a light and a dark version. Choose one in **Settings**.

### 🎛️ Stream Deck
- A **Mic Mute** key for Elgato Stream Deck that shows the real state: green when you're live, red when muted,
  grey when Resonance isn't running. It stays in sync however you mute (keyboard shortcut, tray or profile).
- Download `Resonance-StreamDeck-plugin.zip` from the [latest release](https://github.com/QuantumForce69/Resonance/releases/latest),
  extract it into `%APPDATA%\Elgato\StreamDeck\Plugins`, restart Stream Deck, then drag **Resonance → Mic Mute**
  onto a key. (Or build it yourself with `powershell -File streamdeck\install.ps1`.) Companion apps talk to Resonance over the local pipe `\\.\pipe\resonance`
  ([protocol](src-tauri/src/app/control.rs)).

## Performance

Measured on the same PC with the same apps open, as a percentage of one CPU core:

| | Resonance (tray) | Resonance (window open) | Voicemeeter (tray) |
|---|---|---|---|
| CPU | 0.4–1.1 % | 6 % | 0.7 % |
| Private memory | 13–16 MB | 137 MB | 15 MB |
| Processes | 1 | 1 + WebView2 | 1 |

The whole microphone chain (noise suppression, gate, compressor and limiter) costs about 5 ms of CPU per second of
audio. The audio thread runs at "Pro Audio" priority and never allocates memory.

## Requirements

- Windows 10 or 11 (64-bit) with the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/)
  (preinstalled on Windows 11).
- [VB-Cable](https://vb-audio.com/Cable/) (free) for the processed microphone and call mix. Everything else works
  without it, and the first-run setup links to it.
- A Soundcore Space One or Sony WH-1000XM6, paired over Bluetooth, for the Headphones page (optional). While Resonance is
  connected to the XM6, Sony's Sound Connect app may not be able to control them; quit Resonance to use it.

## Install

1. Download the `Resonance_…_x64-setup.exe` installer from the [latest release](https://github.com/QuantumForce69/Resonance/releases/latest).
2. Run it. The installer isn't code-signed, so Windows SmartScreen may warn you:
   choose **More info → Run anyway**.
3. Follow the first-run setup. Resonance lives in the tray; left-click it for the flyout, right-click for the menu.

Settings, profiles and logs are stored in `%APPDATA%\Resonance`.

## Build from source

Prerequisites: [Node.js](https://nodejs.org/) 20+, [Rust](https://rustup.rs/) (stable, MSVC toolchain) and the
Visual Studio C++ Build Tools.

```powershell
npm.cmd install
npm.cmd run tauri dev      # run with hot reload
npm.cmd run tauri build    # installer → src-tauri/target/release/bundle/nsis/
```

Quit an installed copy of Resonance before running a development build: both want the same tray icon,
hotkeys and audio devices.

### Tests

```powershell
npm.cmd test                                                  # frontend (Vitest)
cd src-tauri; cargo test --lib                                # Rust logic and DSP
cd src-tauri; cargo test --test wasapi -- --ignored           # real audio hardware
cd src-tauri; cargo test --test engine_hw -- --ignored        # processed mic and call mix, needs VB-Cable
```

The hardware tests use your real devices and play short test tones.

GitHub runs the type check, both test suites, the formatter (`cargo fmt`) and Clippy on every push.

## How it works

```
src/                  React 19 + TypeScript + Tailwind UI
  windows/            the main window, tray flyout and first-run setup
  mixer/ mic/ headphones/ devices/ profiles/ settings/
                      one folder per page, with its tests
  components/         controls the pages share
  lib/                state, backend calls and pure logic
src-tauri/src/
  app/                Tauri setup, commands, windows and tray
  app_state/          the controller: settings, profiles, processing, call sends
  engine/             real-time audio: DSP chain, call bus, ducker, resampling and drift correction
  win/                Windows APIs: WASAPI sessions and endpoints, process loopback, start-up shortcut
  headset/            headphone control over Bluetooth: Soundcore (via OpenSCQ30) and Sony
streamdeck/           Stream Deck plugin (Rust): the Mic Mute key
docs/superpowers/     design specs for each phase
docs/testing/         manual test checklist
vendor/openscq30/     Soundcore protocol library, with Resonance's fixes
```

- **Mixer state** is event-driven: Windows notifies Resonance of new sessions and volume changes, so nothing is
  polled while the app sits in the tray.
- **The processed mic** captures your microphone with WASAPI, runs it through the DSP chain and plays it into
  VB-Cable's input; apps record from VB-Cable's output. A PI-controlled resampler absorbs the clock drift between
  the two devices.
- **The call mix** captures individual apps with Windows' per-process loopback and mixes them into the processed
  mic.

## Credits

- [OpenSCQ30](https://github.com/oppzippy/OpenSCQ30): Soundcore headphone protocol
- [SonyHeadphonesClient](https://github.com/mos9527/SonyHeadphonesClient),
  [xm-control](https://github.com/Gronck2/xm-control) and [hush](https://github.com/ismoilovdevml/hush): documentation of
  Sony's headphone protocol
- [nnnoiseless](https://github.com/jneem/nnnoiseless): Rust port of Xiph's [RNNoise](https://github.com/xiph/rnnoise)
- [rubato](https://github.com/HEnquist/rubato): resampling
- [VB-Cable](https://vb-audio.com/Cable/) by VB-Audio: the virtual audio device
- [Tauri](https://tauri.app/), [windows-rs](https://github.com/microsoft/windows-rs), [React](https://react.dev/)
  and [Zustand](https://github.com/pmndrs/zustand)

## Licence

GPL-3.0, because Resonance uses OpenSCQ30. See [LICENSE](LICENSE).
