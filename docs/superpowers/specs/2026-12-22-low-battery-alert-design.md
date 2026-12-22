# Low battery alert: design

**Goal.** Tell the user when to recharge their headphones, with a popup that behaves like a Steam achievement and looks
like Resonance.

**Approved by the user on 2026-12-22**, including an optional chime.

## The setting

On the Headphones page, in the Battery panel:

| Control | Values | Default |
|---|---|---|
| Low battery alert | on / off | off |
| Alert me at | 5% to 50%, in steps of 5 | 20% |
| Play a chime | on / off | off |
| Show a test alert | button | |

The last three show only while the alert is on. They work with the headphones disconnected. The values are saved in
`settings.json` under `ui.batteryAlert`, and older settings files load with the defaults.

## When it alerts

- Once, when the battery is at or below the level and the headphones aren't charging. That includes connecting with a
  battery that's already low.
- Again only after a recharge: the headphones report charging, or the battery rises more than 5 points above the level.
  A wobbling reading or a reconnect doesn't repeat it. Lowering the level while the battery is still above the new one
  also counts as a new level to reach.
- Each headset model has its own alert.
- Turning the setting off forgets earlier alerts. So does quitting Resonance, so low headphones alert once more after a
  restart.
- It runs with no Resonance window open.
- Changing the level doesn't check the battery there and then. The next battery change does.

**Headphones that report steps.** The Space One has five battery steps, so the level is rounded up to the next one: 15%
alerts at 20%, and 25% at 40%. The page says so when the two differ. It may not report charging, so for it a recharge
means going up a step.

## The popup

- 340 × 120 in the bottom right of the main screen's work area, so it sits above the taskbar.
- The card holds a headphone icon on the left, "Headphones at 18%", "WH-1000XM6, time to recharge" and the battery gauge.
  A thin coral line shows the time left.
- It slides up, stays, and slides down, 5.5 seconds in all. With reduced motion in Windows it appears and disappears
  without moving.
- The card floats: the window around it is transparent. It follows Resonance's theme.
- It never takes focus, and clicks pass through it.
- Its window exists only while it's showing, so Resonance uses no extra memory the rest of the time. If the page fails to
  load, the window closes after 15 seconds.
- A second alert while one is showing replaces it and starts the time again.

**The chime** is two soft notes, 0.9 seconds long, made by a script in the repo. Windows plays it on the default output.

## Alternatives considered

- **A Windows notification.** Simple, but it can't look like Resonance and Do Not Disturb hides it.
- **Drawing inside games, as Steam does.** It means injecting code into games, which anti-cheat systems can punish.

## Limits

- Games in exclusive fullscreen can hide the popup. Borderless games shouldn't.
- The XM6's battery is read every 2 minutes, so an alert can be that late.
- Nothing alerts while the headphones aren't connected to this PC, such as when they're cabled to a PS5 controller.

## Parts

| Part | Does |
|---|---|
| `headset/alert.rs` | The rule: given each headset state and the setting, says when an alert is due. No window code. |
| `app/alert.rs` | Keeps the setting, opens, places and closes the popup, and starts the chime. |
| `win/chime.rs` | Plays the sound. |
| `BatteryAlertPopup.tsx` | The card. It asks the backend what to show. |
| `BatteryAlertSettings.tsx` | The controls in the Battery panel. |

## Testing

Automated tests cover the rule (once only, recharge, charging, already low, steps, two headsets), what the popup shows,
its timing and the settings. By hand: the look, the chime, typing during an alert, a real low reading from the XM6, and a
borderless game.
