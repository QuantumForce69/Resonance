import { useEffect, useState } from "react";
import { Headphones } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { BatteryGauge } from "../components/BatteryGauge";
import { getBatteryAlert, onBatteryAlert } from "../lib/api";
import { useTheme } from "../lib/theme";
import type { BatteryAlertView } from "../lib/types";

/** How long the popup stays, including sliding in and out. The animations in styles.css last as long. */
export const ALERT_MS = 5500;

/** The low battery popup, alone in its own click-through window. */
export function BatteryAlertPopup() {
  const [shown, setShown] = useState<{ n: number; alert: BatteryAlertView } | null>(null);
  useTheme(shown?.alert.theme ?? "system");

  useEffect(() => {
    // `n` restarts the animations when a new alert arrives while one is showing.
    const load = () =>
      getBatteryAlert()
        .then((alert) => alert && setShown((s) => ({ n: (s?.n ?? 0) + 1, alert })))
        .catch(() => {});
    void load();
    const unlisten = onBatteryAlert(load);
    return () => void unlisten.then((stop) => stop()).catch(() => {});
  }, []);

  useEffect(() => {
    if (!shown) return;
    const timer = setTimeout(() => void getCurrentWindow().close(), ALERT_MS);
    return () => clearTimeout(timer);
  }, [shown]);

  if (!shown) return null;
  const { name, percent } = shown.alert;
  return (
    <div className="flex h-full items-end overflow-hidden p-3">
      <div key={shown.n} role="alert" className="battery-alert relative w-full overflow-hidden rounded-[10px] border border-groove bg-console">
        <div className="flex items-center gap-3.5 px-4 pt-3.5 pb-4">
          <div className="grid h-12 w-12 shrink-0 place-items-center rounded-lg border border-groove bg-[var(--slot)] text-coral">
            <Headphones size={24} aria-hidden />
          </div>
          <div className="min-w-0 flex-1">
            <div className="num text-[15px] font-medium">Headphones at {percent}%</div>
            <div className="mb-1.5 truncate text-[12px] text-fog">{name}, time to recharge</div>
            <BatteryGauge size="sm" battery={{ level: percent, max: 100, charging: null }} />
          </div>
        </div>
        <div className="battery-alert-time absolute bottom-0 left-0 h-0.5 w-full bg-coral" />
      </div>
    </div>
  );
}
