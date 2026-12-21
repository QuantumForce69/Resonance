import { LEVEL_OPTIONS, ambientOptions, batteryText, connectionLabel, isConnected } from "./headset";
import { makeHeadset } from "../test/fixtures";

describe("headset helpers", () => {
  it("knows when the headphones are usable", () => {
    expect(isConnected(makeHeadset())).toBe(true);
    expect(isConnected(makeHeadset({ connection: { state: "connecting" } }))).toBe(false);
    expect(isConnected(null)).toBe(false);
  });

  it("describes every connection state in plain words", () => {
    expect(connectionLabel({ state: "connected" })).toBe("Connected");
    expect(connectionLabel({ state: "connecting" })).toBe("Connecting…");
    expect(connectionLabel({ state: "notFound" })).toBe("Not found. Switch them on and pair them with this PC");
    expect(connectionLabel({ state: "switchedOff" })).toBe("Switched off. Turn them back on to reconnect");
    expect(connectionLabel({ state: "disconnected", retryInSecs: 10 })).toBe("Not connected, retrying in 10 s");
  });

  it("shows percent only for headphones that report it", () => {
    expect(batteryText({ level: 56, max: 100, charging: false })).toBe("56%");
    expect(batteryText({ level: 4, max: 5, charging: null })).toBe("4 of 5");
  });

  it("offers the three ambient modes and five levels", () => {
    expect(ambientOptions("spaceOne").map((o) => o.label)).toEqual(["Noise cancelling", "Transparency", "Normal"]);
    expect(ambientOptions("wh1000xm6").map((o) => o.label)).toEqual(["Noise cancelling", "Ambient sound", "Off"]);
    expect(LEVEL_OPTIONS.map((o) => o.value)).toEqual([1, 2, 3, 4, 5]);
  });
});
