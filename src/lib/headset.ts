import type { AmbientMode, Battery, HeadsetConnection, HeadsetModel, HeadsetState } from "./types";

const SPACE_ONE_MODES: { value: AmbientMode; label: string }[] = [
  { value: "noiseCanceling", label: "Noise cancelling" },
  { value: "transparency", label: "Transparency" },
  { value: "normal", label: "Normal" },
];

/** Sony's own names for the same three modes. */
const XM6_MODES: { value: AmbientMode; label: string }[] = [
  { value: "noiseCanceling", label: "Noise cancelling" },
  { value: "transparency", label: "Ambient sound" },
  { value: "normal", label: "Off" },
];

export function ambientOptions(model: HeadsetModel | null) {
  return model === "wh1000xm6" ? XM6_MODES : SPACE_ONE_MODES;
}

/** The WH-1000XM6 reports percent; the Space One only reports steps. */
export function batteryText(b: Battery): string {
  return b.max === 100 ? `${b.level}%` : `${b.level} of ${b.max}`;
}

export const LEVEL_OPTIONS = [1, 2, 3, 4, 5].map((n) => ({ value: n, label: String(n) }));

export function isConnected(h: HeadsetState | null): boolean {
  return h?.connection.state === "connected";
}

export function connectionLabel(c: HeadsetConnection): string {
  switch (c.state) {
    case "connected":
      return "Connected";
    case "connecting":
      return "Connecting…";
    case "notFound":
      return "Not found. Switch them on and pair them with this PC";
    case "switchedOff":
      return "Switched off. Turn them back on to reconnect";
    case "disconnected":
      return `Not connected, retrying in ${c.retryInSecs} s`;
  }
}
