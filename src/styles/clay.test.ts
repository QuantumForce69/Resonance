import { readFileSync } from "node:fs";

const css = readFileSync("src/styles/clay.css", "utf8");

/** The colours in one block of clay.css, by name. */
function colours(theme: string): Record<string, string> {
  const block = css.split(`:root[data-look="clay"][data-theme="${theme}"] {`)[1].split("}")[0];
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

describe.each(["light", "dark"])("Clay in %s", (theme) => {
  const c = colours(theme);

  it.each(["paper", "fog", "dim", "lilac", "coral"])("%s text is readable on every surface", (text) => {
    for (const s of SURFACES) expect(contrast(c[text], c[s]), s).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["accent", "cap-edge"])("%s marks stand out from every surface", (mark) => {
    for (const s of SURFACES) expect(contrast(c[mark], c[s]), s).toBeGreaterThanOrEqual(3);
  });

  it("meters stand out from their track", () => {
    expect(contrast(c.accent, c.slot)).toBeGreaterThanOrEqual(3);
  });

  it("text on filled controls is readable", () => {
    expect(contrast(c["on-accent"], c.accent)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(c.night, c.paper)).toBeGreaterThanOrEqual(4.5);
  });
});
