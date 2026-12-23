import { useEffect, useState } from "react";
import { peakToPosition } from "./levels";
import { onFrame } from "./meters";

/** An app still counts as playing this long after its last sound, so pauses don't make the list flicker. */
export const QUIET_MS = 3000;

/** Follows which apps can be heard. `hear` returns the new set of keys when it changes, otherwise null. */
export function createPlaying() {
  const lastHeard = new Map<string, number>();
  let current = "";
  let first = true;
  return {
    hear(levels: Record<string, number>, now: number): Set<string> | null {
      for (const [key, level] of Object.entries(levels)) if (peakToPosition(level) > 0) lastHeard.set(key, now);
      for (const [key, at] of lastHeard) if (now - at > QUIET_MS) lastHeard.delete(key);
      const next = [...lastHeard.keys()].sort().join("\n");
      if (next === current && !first) return null;
      current = next;
      first = false;
      return new Set(lastHeard.keys());
    },
  };
}

/** The apps that can be heard now; null until the first levels arrive. */
export function usePlaying(): Set<string> | null {
  const [playing, setPlaying] = useState<Set<string> | null>(null);
  useEffect(() => {
    const tracker = createPlaying();
    return onFrame((f) => {
      const next = tracker.hear(f.apps, performance.now());
      if (next) setPlaying(next);
    });
  }, []);
  return playing;
}
