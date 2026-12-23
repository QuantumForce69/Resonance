import { act, renderHook } from "@testing-library/react";
import { ingestFrame } from "./meters";
import { createPlaying, QUIET_MS, usePlaying } from "./playing";

describe("createPlaying", () => {
  it("adds an app when it's heard and drops it after a while of silence", () => {
    const p = createPlaying();
    expect(p.hear({ a: 0.5, b: 0 }, 0)).toEqual(new Set(["a"]));
    expect(p.hear({ a: 0, b: 0 }, QUIET_MS)).toBeNull();
    expect(p.hear({ a: 0, b: 0 }, QUIET_MS + 1)).toEqual(new Set());
  });

  it("keeps an app through short pauses", () => {
    const p = createPlaying();
    p.hear({ a: 0.5 }, 0);
    expect(p.hear({ a: 0 }, 2000)).toBeNull();
    expect(p.hear({ a: 0.5 }, 2500)).toBeNull();
    expect(p.hear({ a: 0 }, 5000)).toBeNull();
  });

  it("answers the first time even in silence", () => {
    const p = createPlaying();
    expect(p.hear({ a: 0 }, 0)).toEqual(new Set());
    expect(p.hear({ a: 0 }, 1)).toBeNull();
  });

  it("drops an app that has gone", () => {
    const p = createPlaying();
    p.hear({ a: 0.5 }, 0);
    expect(p.hear({}, QUIET_MS + 1)).toEqual(new Set());
  });
});

describe("usePlaying", () => {
  it("follows the levels", () => {
    const { result } = renderHook(() => usePlaying());
    expect(result.current).toBeNull();
    act(() => ingestFrame({ apps: { "spotify.exe": 0.3 }, master: 0, mic: 0, procIn: 0, procOut: 0 }));
    expect(result.current).toEqual(new Set(["spotify.exe"]));
  });
});
