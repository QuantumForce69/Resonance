import { useBootstrap } from "./lib/bootstrap";
import { useStore } from "./lib/store";
import { useTheme } from "./lib/theme";
import { BatteryAlertPopup } from "./headphones/BatteryAlertPopup";
import { Flyout } from "./windows/Flyout";
import { MainWindow } from "./windows/MainWindow";

const view = new URLSearchParams(window.location.search).get("view");

function MixerWindow() {
  useBootstrap();
  const state = useStore((s) => s.state);
  useTheme(state?.ui.theme ?? "system");
  return view === "flyout" ? <Flyout /> : <MainWindow />;
}

export function App() {
  return view === "alert" ? <BatteryAlertPopup /> : <MixerWindow />;
}
