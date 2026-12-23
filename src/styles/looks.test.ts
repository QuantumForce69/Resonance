import { readFileSync } from "node:fs";

/** The colours in a look's stylesheet for one theme, by name. */
function colours(look: string, theme: string): Record<string, string> {
  const css = readFileSync(`src/styles/${look}.css`, "utf8");
  const block = css.split(`:root[data-look="${look}"][data-theme="${theme}"] {`)[1].split("}")[0];
  return Object.fromEntries([...block.matchAll(/--([\w-]+): (#[0-9a-f]{6});/g)].map((m) => [m[1], m[2]]));
}

function luminance(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

const SURFACES = ["night", "console", "raised"];

describe.each([
  ["clay", "light"],
  ["clay", "dark"],
  ["silver", "light"],
  ["silver", "dark"],
])("%s in %s", (look, theme) => {
  const c = colours(look, theme);

  it.each(["paper", "fog", "dim", "lilac", "coral"])("%s text is readable on every surface", (text) => {
    for (const s of SURFACES) expect(contrast(c[text], c[s]), s).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["accent", "cap-edge"])("%s marks stand out from every surface", (mark) => {
    for (const s of SURFACES) expect(contrast(c[mark], c[s]), s).toBeGreaterThanOrEqual(3);
  });

  it("meters stand out from their track", () => {
    for (const lit of look === "silver" ? [c.on, c.warm, c.coral, c.accent] : [c.accent]) {
      expect(contrast(lit, c.slot), lit).toBeGreaterThanOrEqual(3);
    }
  });

  it("text on filled controls is readable", () => {
    expect(contrast(c["on-accent"], c.accent)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(c.night, c.paper)).toBeGreaterThanOrEqual(4.5);
    if (look !== "silver") return;
    expect(contrast(c.lilac, c.tint)).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#ffffff", c.mute)).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#1d1d1f", c.knob)).toBeGreaterThanOrEqual(4.5);
  });
});

it("Studio's coloured text is readable on a light page", () => {
  const css = readFileSync("src/styles.css", "utf8");
  const text = css.split(':root[data-look="studio"][data-theme="light"] {')[1].split("}")[0].match(/#[0-9a-f]{6}/g)!;
  expect(text).toHaveLength(3);
  for (const t of text) for (const surface of ["#f3f2f7", "#fbfaff", "#ecebf3"]) expect(contrast(t, surface), t).toBeGreaterThanOrEqual(4.5);
});
