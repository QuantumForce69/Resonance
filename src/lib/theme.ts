import { useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Theme } from "./types";

/** Applies light/dark (system or forced). The brand violet accent is fixed by design. */
export function useTheme(pref: Theme) {
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark = pref === "dark" || (pref === "system" && mq.matches);
      document.documentElement.dataset.theme = dark ? "dark" : "light";
    };
    apply();
    try {
      getCurrentWindow()
        .setTheme(pref === "system" ? null : pref)
        .catch(() => {});
    } catch {
      /* not running inside Tauri (tests) */
    }
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [pref]);
}
