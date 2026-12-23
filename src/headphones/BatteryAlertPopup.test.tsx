import { act, render, screen } from "@testing-library/react";
import * as api from "../lib/api";
import { ALERT_MS, BatteryAlertPopup } from "./BatteryAlertPopup";

vi.mock("../lib/api", () => ({ getBatteryAlert: vi.fn(), closeBatteryAlert: vi.fn().mockResolvedValue(undefined), onBatteryAlert: vi.fn().mockResolvedValue(() => {}) }));

describe("BatteryAlertPopup", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.clearAllMocks();
    vi.mocked(api.getBatteryAlert).mockResolvedValue({ id: 1, name: "WH-1000XM6", percent: 20, theme: "light", look: "clay" });
  });
  afterEach(() => vi.useRealTimers());

  it("shows the battery in the chosen theme, then closes its window", async () => {
    await act(async () => void render(<BatteryAlertPopup />));
    expect(screen.getByText("Headphones at 20%")).toBeInTheDocument();
    expect(screen.getByText("WH-1000XM6, time to recharge")).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(document.documentElement.dataset.look).toBe("clay");
    act(() => vi.advanceTimersByTime(ALERT_MS - 1));
    expect(api.closeBatteryAlert).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(api.closeBatteryAlert).toHaveBeenCalledExactlyOnceWith(1);
  });

  it("starts over when another alert arrives", async () => {
    await act(async () => void render(<BatteryAlertPopup />));
    act(() => vi.advanceTimersByTime(ALERT_MS - 500));
    vi.mocked(api.getBatteryAlert).mockResolvedValue({ id: 2, name: "Space One", percent: 40, theme: "dark", look: "studio" });
    await act(async () => vi.mocked(api.onBatteryAlert).mock.calls[0][0]());
    expect(screen.getByText("Headphones at 40%")).toBeInTheDocument();
    act(() => vi.advanceTimersByTime(ALERT_MS - 1));
    expect(api.closeBatteryAlert).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(api.closeBatteryAlert).toHaveBeenCalledExactlyOnceWith(2);
  });
});
