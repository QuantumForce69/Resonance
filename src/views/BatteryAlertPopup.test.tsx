import { act, render, screen } from "@testing-library/react";
import * as api from "../lib/api";
import { ALERT_MS, BatteryAlertPopup } from "./BatteryAlertPopup";

const close = vi.hoisted(() => vi.fn().mockResolvedValue(undefined));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ close, setTheme: () => Promise.resolve() }) }));
vi.mock("../lib/api", () => ({ getBatteryAlert: vi.fn(), onBatteryAlert: vi.fn().mockResolvedValue(() => {}) }));

describe("BatteryAlertPopup", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.clearAllMocks();
    vi.mocked(api.getBatteryAlert).mockResolvedValue({ name: "WH-1000XM6", percent: 20, theme: "light" });
  });
  afterEach(() => vi.useRealTimers());

  it("shows the battery in the chosen theme, then closes its window", async () => {
    await act(async () => void render(<BatteryAlertPopup />));
    expect(screen.getByText("Headphones at 20%")).toBeInTheDocument();
    expect(screen.getByText("WH-1000XM6, time to recharge")).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("light");
    act(() => vi.advanceTimersByTime(ALERT_MS - 1));
    expect(close).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(close).toHaveBeenCalledOnce();
  });

  it("starts over when another alert arrives", async () => {
    await act(async () => void render(<BatteryAlertPopup />));
    act(() => vi.advanceTimersByTime(ALERT_MS - 500));
    vi.mocked(api.getBatteryAlert).mockResolvedValue({ name: "Space One", percent: 40, theme: "dark" });
    await act(async () => vi.mocked(api.onBatteryAlert).mock.calls[0][0]());
    expect(screen.getByText("Headphones at 40%")).toBeInTheDocument();
    act(() => vi.advanceTimersByTime(ALERT_MS - 1));
    expect(close).not.toHaveBeenCalled();
  });
});
