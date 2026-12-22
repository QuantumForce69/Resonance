// Writes src-tauri/sounds/chime.wav: two soft rising notes, 0.9 s, 22 kHz mono.
// Run from the repo root: node scripts/make-chime.mjs
import { mkdirSync, writeFileSync } from "node:fs";

const RATE = 22050;
const NOTES = [
  { hz: 587.33, at: 0 },
  { hz: 880, at: 0.14 },
];
const total = Math.round(RATE * 0.9);
const wav = Buffer.alloc(44 + total * 2);
wav.write("RIFF", 0);
wav.writeUInt32LE(36 + total * 2, 4);
wav.write("WAVEfmt ", 8);
wav.writeUInt32LE(16, 16);
wav.writeUInt16LE(1, 20);
wav.writeUInt16LE(1, 22);
wav.writeUInt32LE(RATE, 24);
wav.writeUInt32LE(RATE * 2, 28);
wav.writeUInt16LE(2, 32);
wav.writeUInt16LE(16, 34);
wav.write("data", 36);
wav.writeUInt32LE(total * 2, 40);
for (let i = 0; i < total; i++) {
  let s = 0;
  for (const { hz, at } of NOTES) {
    const t = i / RATE - at;
    if (t >= 0) s += Math.min(t / 0.008, 1) * Math.exp(-t * 6) * (Math.sin(2 * Math.PI * hz * t) + 0.2 * Math.sin(4 * Math.PI * hz * t));
  }
  const end = Math.min((total - i) / (RATE * 0.05), 1);
  wav.writeInt16LE(Math.round(s * end * 0.16 * 32767), 44 + i * 2);
}
mkdirSync("src-tauri/sounds", { recursive: true });
writeFileSync("src-tauri/sounds/chime.wav", wav);
