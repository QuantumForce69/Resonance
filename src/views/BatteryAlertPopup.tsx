import { useEffect, useState } from "react";
import { Headphones } from "lucide-react";
import { BatteryGauge } from "../components/BatteryGauge";
import { closeBatteryAlert, getBatteryAlert, onBatteryAlert } from "../lib/api";
import { useTheme } from "../lib/theme";
import type { BatteryAlertView } from "../lib/types";

/** How long the popup stays, including sliding in and out. */
export const ALERT_MS = 5500;

/** The low battery popup, alone in its own click-through window. */
export function BatteryAlertPopup() {
  const [shown, setShown] = useState<BatteryAlertView | null>(null);
  useTheme(shown?.theme ?? "system");

  useEffect(() => {
    const load = () =>
      getBatteryAlert()
        .then(setShown)
        .catch(() => {});
    // Listening comes first, so an alert that arrives while this one loads isn't missed.
    const unlisten = onBatteryAlert(load);
    void unlisten.then(load, load);
    return () => void unlisten.then((stop) => stop()).catch(() => {});
  }, []);

  useEffect(() => {
    if (!shown) return;
    const timer = setTimeout(() => void closeBatteryAlert(shown.id), ALERT_MS);
    return () => clearTimeout(timer);
  }, [shown]);

  if (!shown) return null;
  const { id, name, percent } = shown;
  const animationDuration = `${ALERT_MS}ms`;
  return (
    <div className="flex h-full items-end overflow-hidden p-3">
      <div
        key={id} // a new alert starts the animations again
        role="alert"
        className="battery-alert relative w-full overflow-hidden rounded-[10px] border border-groove bg-console"
        style={{ animationDuration }}
      >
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
        <div className="battery-alert-time absolute bottom-0 left-0 h-0.5 w-full bg-coral" style={{ animationDuration }} />
      </div>
    </div>
  );
}
