import { testBatteryAlert } from "../lib/api";
import { batteryAlertStep } from "../lib/headset";
import { attempt, run, useStore } from "../lib/store";
import type { Battery, BatteryAlert } from "../lib/types";
import { Slider } from "../components/Slider";
import { ToggleRow } from "../components/ui";

const MIN = 5;
const MAX = 50;
const STEP = 5;
const STEPS = (MAX - MIN) / STEP;

/** The low battery popup's settings, saved with the app settings. */
export function BatteryAlertSettings({ battery }: { battery: Battery | null }) {
  const ui = useStore((s) => s.state?.ui);
  if (!ui) return null;
  const alert = ui.batteryAlert;
  const set = (change: Partial<BatteryAlert>) => run({ type: "setUiSettings", ui: { ...ui, batteryAlert: { ...alert, ...change } } });
  const toPercent = (x: number) => MIN + Math.round(x * STEPS) * STEP;
  const step = batteryAlertStep(alert.percent, battery);

  return (
    <>
      <ToggleRow
        label="Low battery alert"
        hint="Shows a popup when it's time to recharge"
        checked={alert.enabled}
        onChange={(enabled) => set({ enabled })}
      />
      {alert.enabled && (
        <>
          <div>
            <div className="mb-2 flex justify-between text-[13px] text-fog">
              <span>Alert me at</span>
              <span className="num">{alert.percent}%</span>
            </div>
            <Slider
              label="Alert me at"
              className="w-full"
              value={(alert.percent - MIN) / (MAX - MIN)}
              steps={STEPS}
              valueText={(x) => `${toPercent(x)}%`}
              onChange={(x) => set({ percent: toPercent(x) })}
            />
            {step !== alert.percent && (
              <p className="mt-1.5 mb-0 text-[12px] text-fog">These headphones report their battery in steps, so you'll be alerted at {step}%.</p>
            )}
          </div>
          <ToggleRow label="Play a chime" hint="A soft sound with the popup" checked={alert.chime} onChange={(chime) => set({ chime })} />
          <button type="button" className="key self-start" onClick={() => attempt(testBatteryAlert)}>
            Show a test alert
          </button>
        </>
      )}
    </>
  );
}
