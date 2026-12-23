# Silver look: design

**Goal.** A third look for Resonance, clean and bright in the manner of Apple's own apps. Requested by the user on
2026-12-23, after trying Clay. It is built the same way as [Clay](2026-12-23-clay-look-design.md): one stylesheet,
`src/styles/silver.css`, under `data-look="silver"`, saved as `ui.look`. Studio stays the default, and neither Studio
nor Clay changes.

**Name.** "Silver", a material like the other two. Resonance is public, so there is no Apple name, logo or font in it.
The type is Inter (Open Font License), bundled for Latin and Latin Extended.

| Part | Silver |
|---|---|
| Surfaces | White cards on light grey, or graphite. Hairline borders, no shadows or gradients |
| Sliders | A round white knob; the track is blue up to it. `Slider` passes its position to the stylesheet as `--at` |
| Switches | Green when on, grey when off |
| Meters | A solid bar: green, then amber, then red near clipping |
| Buttons | Grey fill, no border. Selected or active is blue on a blue tint |
| Muted | Solid red buttons, and a red outline on the mic key |
| Tabs and pickers | The selected one sits on a pill |

**Not included.** See-through "glass". Blurring what is behind a window full of moving meters means redrawing it on
every frame, and low CPU use is one of Resonance's main goals.

**Checks.** `looks.test.ts` holds text to 4.5:1 and marks to 3:1 in both themes of Clay and Silver. Two controls keep
low contrast at their edges, as on a Mac: white knobs on a light track, and grey button fills. The colour of the track
and the button's label carry the meaning.
