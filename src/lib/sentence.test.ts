import { makeApp, makeDevice, makeState } from "../test/fixtures";
import { mixerSentence } from "./sentence";
import type { App, UiState } from "./types";

const app = (name: string, p: Partial<App> = {}) => makeApp({ key: name, name, ...p });
const system = app("System sounds", { isSystem: true });

/** The sentence without its part about the mic. Every app that isn't silent is heard. */
function sound(apps: App[], silent: string[] = [], p: Partial<UiState> = {}) {
  const state = makeState({ apps, ...p });
  return mixerSentence(state, new Set(apps.map((a) => a.key).filter((k) => !silent.includes(k)))).replace(" Your mic is live.", "");
}
const muteOutput = () => makeState().devices.map((d) => (d.id === "out1" ? { ...d, muted: true } : d));

describe("what is playing", () => {
  it("names up to three apps", () => {
    expect(sound([app("Spotify"), system])).toBe("Spotify is playing through Headphones.");
    expect(sound([app("Spotify"), app("Discord")])).toBe("Spotify and Discord are playing through Headphones.");
    expect(sound([app("Spotify"), app("Discord"), app("Steam")])).toBe("Spotify, Discord and Steam are playing through Headphones.");
  });

  it("counts the rest from four", () => {
    const apps = ["Spotify", "Discord", "Steam", "Zen", "Game"].map((n) => app(n));
    expect(sound(apps.slice(0, 4))).toBe("Spotify, Discord and 2 others are playing through Headphones.");
    expect(sound(apps)).toBe("Spotify, Discord and 3 others are playing through Headphones.");
  });

  it("says where two apps on different devices play", () => {
    expect(sound([app("Spotify", { output: "out2" }), app("Discord")])).toBe(
      "Spotify is playing through Speakers, and Discord through Headphones.",
    );
  });

  it("counts the devices otherwise", () => {
    expect(sound([app("Spotify", { output: "out2" }), app("Discord"), app("Steam")])).toBe(
      "Spotify, Discord and Steam are playing through 2 devices.",
    );
  });

  it("falls back to the default when an app's device is unplugged", () => {
    expect(sound([app("Spotify", { output: "gone" })])).toBe("Spotify is playing through Headphones.");
  });

  it("leaves out silent and muted apps", () => {
    expect(sound([app("Spotify"), app("Discord"), app("Steam", { muted: true })], ["Discord"])).toBe("Spotify is playing through Headphones.");
  });
});

describe("when nothing can be heard", () => {
  it("says where sound would go", () => {
    expect(sound([system])).toBe("Nothing is playing. Sound goes to Headphones.");
    expect(sound([app("Spotify"), app("Discord", { muted: true })], ["Spotify"])).toBe("Nothing is playing. Sound goes to Headphones.");
  });

  it("says when every app is muted", () => {
    expect(sound([app("Spotify", { muted: true }), system])).toBe("Every app is muted.");
  });

  it("says when the output is muted, unless an app plays elsewhere", () => {
    expect(sound([app("Spotify")], [], { devices: muteOutput() })).toBe("Headphones is muted.");
    expect(sound([app("Spotify", { output: "out2" }), app("Discord")], [], { devices: muteOutput() })).toBe("Spotify is playing through Speakers.");
  });

  it("says when there's no output", () => {
    const devices = makeState().devices.filter((d) => d.flow === "capture");
    expect(sound([app("Spotify")], [], { devices })).toBe("There's no output device.");
  });
});

describe("the mic", () => {
  const mic = (p: Partial<UiState>, muted = true) => {
    const devices = [makeDevice({ id: "out1", name: "Headphones", defaultConsole: true }), makeDevice({ id: "m", flow: "capture", defaultConsole: true, muted })];
    return mixerSentence(makeState({ apps: [], devices, ...p }), new Set()).replace("Nothing is playing. Sound goes to Headphones. ", "");
  };

  it("is live or muted", () => {
    expect(mic({}, false)).toBe("Your mic is live.");
    expect(mic({})).toBe("Your mic is muted.");
  });

  it("explains push to talk", () => {
    expect(mic({ mic: { hotkey: "Ctrl+Shift+M", mode: "pushToTalk" } })).toBe("Your mic is muted until you hold Ctrl Shift M.");
    expect(mic({ mic: { hotkey: null, mode: "pushToTalk" } })).toBe("Your mic is muted.");
  });

  it("may be missing", () => {
    expect(mic({ devices: [makeDevice({ id: "out1", name: "Headphones", defaultConsole: true })] })).toBe("No mic is connected.");
  });
});
