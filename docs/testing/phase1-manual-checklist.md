# Phase 1 manual checklist

Run with `npm.cmd run tauri dev` (or the installed build). Tick each item.

## Tray & windows
- [ ] Tray icon appears at launch; tooltip says "Resonance".
- [ ] Left-click opens the flyout above the taskbar, horizontally clamped on screen.
- [ ] Clicking the tray icon again, clicking elsewhere, or pressing Esc closes the flyout.
- [ ] Flyout position is correct on a second monitor and at 125%/150% scaling.
- [ ] Main window: drag by titlebar, minimize, maximize, close → hides to tray (process keeps running).
- [ ] Tray menu: Open / Toggle microphone mute / Quit work. Launching a second copy focuses the first.

## Mixer
- [ ] Every app playing sound appears with the correct icon and friendly name; System sounds appears last.
- [ ] Volume and mute changes match the Windows volume mixer both ways (change it in Windows → Resonance updates within ~0.25 s).
- [ ] Meters move with the audio and stop when the app is silent.
- [ ] Routing an app to another output moves its sound; "Default" moves it back.
- [ ] Restart Spotify (or any app) → its saved volume/mute is restored.

## Devices
- [ ] Set default and communications devices; Windows Sound settings reflect it.
- [ ] Rename (Enter saves, Esc cancels), hide/unhide; names persist after restarting Resonance.
- [ ] Unplug/turn off the Space One → shown as Unplugged; reconnect → active again, routing restored.

## Microphone
- [ ] Level slider and mute match Windows; mic meter moves when speaking.
- [ ] Boost control appears only if the mic driver supports it and changes the Windows "Levels" boost.
- [ ] Ctrl+Shift+M toggles mute from any app, including a fullscreen game; tray icon shows the red badge.
- [ ] Push to talk: muted at rest, unmuted while held. Push to mute: the reverse.
- [ ] Recording a new hotkey works; Backspace clears it; a combo used by another app shows a readable error.

## Resilience
- [ ] Restart the "Windows Audio" service (`services.msc`) → Resonance recovers within a second.
- [ ] Sleep and wake the PC → Resonance still works.
- [ ] Corrupt `%APPDATA%\Resonance\settings.json` → app starts with defaults and a `settings.bad-*.json` backup exists.
- [ ] CPU usage with the window hidden stays near 0%.


## Phase 2 — Space One
- [ ] Headphones tab shows the Space One as connected with battery, firmware and serial.
- [ ] Mode lever switches noise cancelling / transparency / normal, and you hear the change.
- [ ] Manual noise-cancelling levels 1–5 and transparency levels 1–5 apply; Adaptive shows its current level.
- [ ] Wind-noise reduction toggles.
- [ ] Choosing an EQ preset changes the sound; moving a fader switches the picker to Custom and the sound follows smoothly.
- [ ] Pressing the headphones' own ANC button updates Resonance within about a second.
- [ ] Turning the headphones off shows "Not connected, retrying…"; turning them on reconnects without clicking Retry.
- [ ] The tray flyout strip shows battery and switches mode.

## Phase 3a — Processed mic (needs VB-Cable from https://vb-audio.com/Cable/)

- [ ] Without VB-Cable: Microphone page shows the install message; "Get VB-Cable" opens the download page; everything else works.
- [ ] Turn Processing on: Windows Sound settings show "CABLE Output" as default and communications mic; the flyout mic key shows "Processed".
- [ ] Discord/Teams voice test with "Default" input: voice is clear, fan/keyboard noise suppressed, no echo, no crackle over 10 minutes.
- [ ] Gate: silence between words is quiet; raising the threshold cuts more; Advanced Hold/Release behave.
- [ ] Compressor: loud and soft speech end up closer in level; Amount 0 vs 100 is clearly different; Auto makeup toggles.
- [ ] Limiter: shouting never clips in a recording (Audacity on CABLE Output).
- [ ] Monitoring: "Hear yourself" plays the processed mic in the headphones; level slider works; off by default.
- [ ] Mute key/shortcut mutes what apps hear while processing is on.
- [ ] Unplug the source mic: status shows "Paused" with a reason; plug it back in: processing resumes within a few seconds.
- [ ] Turn Processing off: the previous default and communications mics come back.
- [ ] Quit from the tray while processing: previous mics come back; relaunch: processing turns itself back on.
- [ ] Kill Resonance in Task Manager while processing, relaunch, turn Processing off: the original mics come back.
- [ ] Change the default mic in Windows while processing is on, then turn Processing off: your manual choice is kept.

## Phase 3b — Call mix (needs Processing on)

- [ ] Mixer: every app (not System sounds) has a Call key; with Processing off it's dimmed and explains why.
- [ ] Send Spotify: the key lights, a Send knob appears; in a Discord voice test the other side hears the music and you.
- [ ] You still hear Spotify on your own speakers/headphones, unchanged.
- [ ] Send level and "Apps in call" both change how loud the music is in the call.
- [ ] Ducking: the music drops while you talk and comes back about half a second after you stop; "Duck by" changes how much; turning ducking off keeps it steady.
- [ ] Chrome with several tabs playing: heard once, not doubled.
- [ ] Close Spotify while sent, reopen it and play: it's heard in the call again without touching anything.
- [ ] Sending Discord shows the echo warning.
- [ ] Turn Processing off and on: sends come back. Quit and relaunch: sends are remembered.
- [ ] Loud music never clips in a recording of CABLE Output.

## Phase 4 — Profiles, Start with Windows, first-run setup

- [ ] First launch after installing shows the welcome; Skip or Done closes it for good.
- [ ] Save "Gaming" (Apps + Headphones) with the game loud and ANC on; save "Work" (Apps + Headphones) with music low and transparency on.
- [ ] Switching from the tray flyout restores the volumes and the headphone mode; the active button is lit.
- [ ] Save "Call" (Mic & processing): processing on, Spotify sent; switching to it turns processing on and sends Spotify.
- [ ] A profile with only Default output leaves app volumes alone.
- [ ] With the Space One off, switching to Gaming applies the apps and says the headphones were skipped.
- [ ] An app that wasn't running gets its saved volume and output when it starts.
- [ ] Update, Rename and Delete (with confirmation) work; deleting the active profile clears the highlight.
- [ ] Start with Windows on: sign out and in → Resonance is in the tray, no window. Off: it doesn't start.

## Restart audio

- [ ] With music playing and Processing on, tray menu → **Restart audio**. Sound comes back within about 3 s, the
      Space One reconnects, and Windows' default mic is still CABLE Output.
- [ ] Settings → **Restart audio**: the button shows "Restarting…" and is disabled until it finishes.
- [ ] **Ctrl+R** in the main window restarts audio. Ctrl+R while typing in a text field does nothing. Holding Ctrl+R
      restarts only once.
- [ ] `resonance.exe -r` from a terminal while Resonance runs restarts audio without opening a window.
- [ ] `{"command":"restartAudio"}` on `\.\pipe\resonance` restarts audio.
- [ ] Settings → turn on **Restart audio when a device comes back**. Unplug a USB device Resonance is using: a
      "… disconnected" notice appears. Plug it back in: audio restarts once, about 2 s later.
- [ ] With the setting off, unplugging and replugging does nothing extra.

## Sony WH-1000XM6

Wear the headphones, connected to this PC, with Sound Connect closed on the phone.

- [ ] The Headphones page shows the XM6 with a battery percentage and firmware, and no EQ, strength or serial number.
- [ ] Noise cancelling / Ambient sound / Off switch from the page and the tray flyout, and you hear each change.
- [ ] In Ambient sound, dragging the level is smooth and audible. "Adjust automatically" disables the slider.
- [ ] Focus on voice changes what you hear. Changing one setting leaves the others alone.
- [ ] Pressing the NC/AMB button updates Resonance within about a second.
- [ ] Save a profile in Ambient sound with a level of 5, switch to noise cancelling at another level, then apply the
      profile: the headphones go to ambient sound at 5.
- [ ] Power off asks first. Cancel does nothing. "Power off now" turns them off and shows "Switched off".
- [ ] Turning them back on reconnects without clicking anything.
- [ ] Restart audio reconnects the XM6.
- [ ] With the Space One connected too, changing the Windows output between them switches the page to that headset.
- [ ] A profile saved before this version still applies to the Space One. After Update with the XM6 connected, it applies
      to both.
- [ ] Open Sound Connect on the phone while Resonance is connected. Note whether it can still control the headphones, and
      correct the README if it can.

## Low battery alert

- [ ] Headphones → Battery: **Low battery alert** is off at first. Turning it on shows the slider, the chime switch and
      the test button. All of them keep their values after quitting and reopening Resonance.
- [ ] **Show a test alert** slides a popup up in the bottom right of the main screen, above the taskbar. It leaves after
      about 5 seconds.
- [ ] While typing in another app, a test alert doesn't interrupt the typing, and clicks go through the popup.
- [ ] With the chime on, the test alert plays it once at a comfortable volume. Resonance doesn't appear in its own mixer.
- [ ] The popup follows the light and dark theme.
- [ ] Set the level just above the current battery. The alert appears by itself at the next battery change, once, with
      no Resonance window open.
- [ ] Plugging the headphones in to charge and unplugging them below the level brings the alert again.
- [ ] The popup shows over a game in borderless mode.
