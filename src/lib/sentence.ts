import { hotkeyWords } from "./hotkey";
import { defaultMic, defaultOutput } from "./store";
import type { App, UiState } from "./types";

/** "A", "A and B", "A, B and C", or "A, B and 3 others". */
function list(names: string[]): string {
  if (names.length > 3) return `${names[0]}, ${names[1]} and ${names.length - 2} others`;
  if (names.length < 2) return names[0] ?? "";
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

function soundPart(state: UiState, playing: ReadonlySet<string>): string {
  const out = defaultOutput(state);
  if (!out) return "There's no output device.";
  const deviceOf = (a: App) => state.devices.find((d) => d.id === a.output && d.state === "active") ?? out;

  const apps = state.apps.filter((a) => !a.isSystem);
  const heard = apps.filter((a) => playing.has(a.key) && !a.muted && !deviceOf(a).muted);
  const names = heard.map((a) => a.name);
  const devices = [...new Set(heard.map(deviceOf))];

  if (heard.length === 2 && devices.length === 2) {
    return `${names[0]} is playing through ${devices[0].name}, and ${names[1]} through ${devices[1].name}.`;
  }
  if (heard.length > 0) {
    const where = devices.length === 1 ? devices[0].name : `${devices.length} devices`;
    return `${list(names)} ${names.length === 1 ? "is" : "are"} playing through ${where}.`;
  }
  if (out.muted) return `${out.name} is muted.`;
  if (apps.length > 0 && apps.every((a) => a.muted)) return "Every app is muted.";
  return `Nothing is playing. Sound goes to ${out.name}.`;
}

function micPart(state: UiState): string {
  const mic = defaultMic(state);
  if (!mic) return "No mic is connected.";
  if (!mic.muted) return "Your mic is live.";
  const { hotkey, mode } = state.mic;
  return mode === "pushToTalk" && hotkey ? `Your mic is muted until you hold ${hotkeyWords(hotkey)}.` : "Your mic is muted.";
}

/** What the mixer is doing, in words. `playing` holds the keys of the apps that can be heard. */
export function mixerSentence(state: UiState, playing: ReadonlySet<string>): string {
  return `${soundPart(state, playing)} ${micPart(state)}`;
}
