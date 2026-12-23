# Clay look: design

**Goal.** A second look for Resonance that feels like it was made by Claude: warm, quiet and plain-spoken. The current
look stays as it is and stays the default.

**Status.** The direction (Clay look with a sentence at the top of the mixer) was approved by the user on 2026-12-23.
The full design was approved the same day.

## The setting

In Settings, above Theme:

| Control | Values | Default |
|---|---|---|
| Look | Studio / Clay | Studio |
| Theme | System / Light / Dark | unchanged |

The two are independent, so Clay has a light and a dark version. A change applies at once to every open Resonance window.
The choice is saved in `settings.json` as `ui.look`, and older settings files load as Studio. Going back to an older
version of Resonance ignores the choice and forgets it at its next save.

**Name.** "Clay", with no Claude or Anthropic name or logo anywhere. Resonance is public and must not look like an
official product.

## The sentence

On the Mixer page, a sentence in plain English replaces the title and its subtitle. The word "Mixer" stays as a heading
for screen readers. Studio keeps its title.

> Spotify and Discord are playing through WH-1000XM6. Your mic is live.

It is fixed wording filled in from what Resonance already knows. It uses no AI and sends nothing anywhere.

**First part**, the first rule that applies:

| Situation | Sentence |
|---|---|
| No output device | There's no output device. |
| Something is playing | *see below* |
| The default output is muted | WH-1000XM6 is muted. |
| Every app is muted (system sounds aside) | Every app is muted. |
| Otherwise | Nothing is playing. Sound goes to WH-1000XM6. |

**What is playing:**

| Playing | Sentence |
|---|---|
| 1 app | Spotify is playing through WH-1000XM6. |
| 2 or 3 apps | Spotify, Discord and Steam are playing through WH-1000XM6. |
| 4 or more | Spotify, Discord and 3 others are playing through WH-1000XM6. |
| 2 apps, each on its own device | Spotify is playing through Speakers, and Discord through WH-1000XM6. |
| Any other mix of devices | Spotify, Discord and Steam are playing through 2 devices. |

**Second part:** "Your mic is live.", "Your mic is muted.", or "No mic is connected." With push to talk, a muted mic reads
"Your mic is muted until you hold Ctrl Shift M."

**What counts as playing.** Resonance lists every app that has sound open, even a silent one, so the list alone would
make the sentence untrue. An app counts as playing once its live level is heard, and stops counting after 3 seconds of
silence, so gaps between words or tracks don't make the sentence flicker. A muted app, or one whose device is muted,
doesn't count. System sounds are never named. Apps keep the mixer's order.

**Behaviour.**
- The page redraws only when the wording changes, not with every level reading.
- The space for two lines is always reserved, so the faders don't move. A longer sentence is cut with "…" and shown in full
  on hover.
- It isn't announced to screen readers as it changes, because it changes by itself.

## Colours

| Role | Existing name | Light | Dark |
|---|---|---|---|
| Background | `night` | `#F6F2EA` | `#262421` |
| Panels | `console` | `#FDFBF6` | `#302D29` |
| Raised areas | `raised` | `#EFE9DD` | `#3A3631` |
| Lines | `groove` | `#E3DBCD` | `#454039` |
| Tracks | `slot`, `ladder-off` | `#E6DED0` | `#48423B` |
| Text | `paper` | `#2B2723` | `#F3EDE2` |
| Secondary text | `fog` | `#5C534A` | `#B5AB9D` |
| Faint text | `dim` | `#70665B` | `#ADA396` |
| Clay, for fills | `accent` | `#B9573A` | `#D97757` |
| Clay, for text | `lilac` | `#9A4527` | `#EDA187` |
| Warnings, delete, power off | `coral` | `#A02F26` | `#F0958A` |
| Control outlines | `cap-edge` | `#857A6E` | `#958B7F` |

Light mode uses a deeper clay than dark because the brighter one is too faint on paper.

Some colours have two jobs in Studio that Clay must separate, so these names are added. In Studio they keep today's
values, so nothing there changes:

- **`muted`**, the "Muted" readouts. Studio: coral. Clay: the text colour.
- **`on-accent`**, text on a filled control. Studio: white. Clay: white in light (4.7:1), dark charcoal
  `#2B2723` in dark (4.8:1).

**Contrast.** Text is at least 4.5:1 on the background, panels and raised areas. Fills, outlines and other marks that carry
meaning are at least 3:1 against what they sit on. A test checks the pairs above, so a later colour change can't
quietly break them.

## Type

- **Source Serif 4** for the sentence, page and section titles, and the Resonance name in the title bar. Regular weight.
- **Hanken Grotesk** for everything else, with equal-width figures for levels.

Both are under the Open Font License and are bundled, so nothing is downloaded. Only the Latin files are included, about
150 KB in all. Device and app names in other alphabets fall back to Georgia and Segoe UI. The windows load these fonts only
when Clay is on.

## Controls

The controls keep their positions, sizes, labels and keyboard behaviour. Only how they're drawn changes.

| Control | Clay |
|---|---|
| Faders | A round handle with a dark outline on a plain track |
| Meters | A solid clay bar with rounded ends and no segments, in the warning colour near clipping. The peak mark is a thin line in the text colour |
| Buttons | Pill-shaped, with a thin outline, flat |
| Muted | Solid dark with light text (reversed in dark mode). Never clay and never red |
| Mic live | A thin clay outline with a clay dot |
| Mic muted | Solid dark, like every other mute |
| Selected or active (profile, Call key) | Clay outline and clay text |
| Mode lever, knobs | The same shapes, flat, with a clay mark |
| Battery | Clay cells, with the warning colour when low |
| Panels | Flat with a thin line. No shine, glow or shadow |

Studio shows "muted" with a glow and a colour. Clay shows it with a solid fill and the word or a crossed-out icon, so it
doesn't rely on colour.

**Motion.** Nothing new moves. The sentence changes without animation.

## Where it applies

The main window's six pages, the tray mixer, the first-run setup, notices and the low battery popup. The tray mixer keeps
"Playing through" and doesn't get the sentence, because there's no room.

The app icon, tray icon and Stream Deck key don't change. The small logo in the title bar takes the clay colour.

## How it's built

- **Settings (Rust).** `UiSettings` gains `look: Look`, an enum of `Studio` (default) and `Clay`. The battery popup gets it
  from its address, like every window, and no longer carries its own copy of the theme.
- **Switching.** `useTheme` also sets `data-look` on the page. Clay is one block of colour values plus rules for the shared
  classes (`.fader`, `.ladder`, `.key`, `.console`, `.mic-live` and so on) in its own file, `src/styles/clay.css`.
- **Tidying first.** The few glows and shadows written inside components (mode lever, battery gauge, channel strip) move
  into the stylesheet, so a look can change them. Studio must look identical afterwards.
- **No flash on opening.** Windows are created each time they open, so without care a Clay user would see Studio's colours
  for a moment. Rust passes the look and theme in the window's address, and `index.html` applies them before the first
  paint, as it already does for the kind of window.
- **The sentence.** `src/lib/sentence.ts` turns the state and the set of playing apps into text, with no other inputs. A
  small hook next to the meter code keeps the set of playing apps. It runs only while the Mixer page is open.

## Checks

- **Automatic:** every row of the sentence tables; the 3-second rule; muted apps and devices; settings files with and
  without `look`; the Settings control; the contrast pairs.
- **By eye:** screenshots of every page, the tray mixer, first-run setup and the battery popup, in Clay light and dark, with
  things muted and unmuted. Before-and-after screenshots of Studio, which must match.
- **Performance:** memory and processor use with the window open and in the tray, compared with Studio. Clay should be no
  worse beyond ordinary variation. In the tray it can't differ, because no window is loaded.
- **The user** tries a test build before anything is merged.

## Alternatives considered

- **Colours only.** Much less work, but it keeps the studio hardware feel: an orange Resonance, not a different one.
- **Replacing the current look.** It would take away a design the user likes.
- **A full theme editor.** Much more to build and test, for something nobody has asked for.
- **Sentences written by an AI model.** They would need a connection or a large download, and could be wrong.

## Limits

- The wording is English only, like the rest of Resonance.
- Very quiet sound may not count as playing.
- An app that plays through several devices at once is named with one of them.
