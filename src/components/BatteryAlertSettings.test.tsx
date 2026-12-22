import { act, fireEvent, render, screen } from "@testing-library/react";
import * as api from "../lib/api";
import { useStore } from "../lib/store";
import type { Battery, BatteryAlert } from "../lib/types";
import { makeState } from "../test/fixtures";
import { BatteryAlertSettings } from "./BatteryAlertSettings";

vi.mock("../lib/api", () => ({ send: vi.fn().mockResolvedValue(undefined), testBatteryAlert: vi.fn().mockResolvedValue(undefined) }));

const PERCENT: Battery = { level: 56, max: 100, charging: false };
const STEPS: Battery = { level: 4, max: 5, charging: null };

function show(alert: Partial<BatteryAlert>, battery = PERCENT) {
  const state = makeState();
  state.ui.batteryAlert = { ...state.ui.batteryAlert, ...alert };
  act(() => useStore.setState({ state }));
  render(<BatteryAlertSettings battery={battery} />);
  return (batteryAlert: BatteryAlert) => expect(api.send).toHaveBeenCalledWith({ type: "setUiSettings", ui: { ...state.ui, batteryAlert } });
}

describe("BatteryAlertSettings", () => {
  beforeEach(() => vi.clearAllMocks());

  it("shows only the switch until it's turned on", () => {
    const expectSaved = show({});
    expect(screen.queryByRole("slider")).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "Low battery alert" }));
    expectSaved({ enabled: true, percent: 20, chime: false });
  });

  it("moves the level in steps of 5%", () => {
    const expectSaved = show({ enabled: true });
    fireEvent.change(screen.getByRole("slider", { name: "Alert me at" }), { target: { value: "4" } }); // four steps above 5%
    expectSaved({ enabled: true, percent: 25, chime: false });
  });

  it("turns the chime on and shows a test alert", () => {
    const expectSaved = show({ enabled: true });
    fireEvent.click(screen.getByRole("switch", { name: "Play a chime" }));
    expectSaved({ enabled: true, percent: 20, chime: true });
    fireEvent.click(screen.getByRole("button", { name: "Show a test alert" }));
    expect(api.testBatteryAlert).toHaveBeenCalledOnce();
  });

  it("explains when the headphones can only alert at a higher step", () => {
    show({ enabled: true, percent: 15 }, STEPS);
    expect(screen.getByText(/alerted at 20%/)).toBeInTheDocument();
  });

  it("says nothing about steps when the level is exact", () => {
    show({ enabled: true, percent: 15 });
    expect(screen.queryByText(/in steps/)).toBeNull();
  });
});
