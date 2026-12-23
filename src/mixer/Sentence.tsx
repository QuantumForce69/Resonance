import { usePlaying } from "../lib/playing";
import { mixerSentence } from "../lib/sentence";
import type { UiState } from "../lib/types";

/** Keeps names like WH-1000XM6 on one line: an invisible joiner after a hyphen stops a line break there. */
const unbroken = (text: string) => text.replaceAll("-", "-\u2060");

/** The Clay look's heading for the mixer: what's happening, in words. Two lines high, so the faders never move. */
export function Sentence({ state }: { state: UiState }) {
  const playing = usePlaying();
  const text = playing && mixerSentence(state, playing);
  return (
    <div className="flex h-[60px] shrink-0 items-center">
      <h1 className="sr-only">Mixer</h1>
      {text && (
        <p className="sentence m-0 line-clamp-2 max-w-[80ch]" title={text}>
          {unbroken(text)}
        </p>
      )}
    </div>
  );
}
