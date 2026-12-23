import { useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Look, Theme } from "./types";

/** Applies the theme (system or forced) and the look. Until they are known, the ones the window opened in stay. */
export function useTheme(style: { theme: Theme; look: Look } | null | undefined) {
  const theme = style?.theme;
  const look = style?.look;

  useEffect(() => {
    if (look) document.documentElement.dataset.look = look;
  }, [look]);

  useEffect(() => {
    if (!theme) return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark = theme === "dark" || (theme === "system" && mq.matches);
      document.documentElement.dataset.theme = dark ? "dark" : "light";
    };
    apply();
    try {
      getCurrentWindow()
        .setTheme(theme === "system" ? null : theme)
        .catch(() => {});
    } catch {
      /* not running inside Tauri (tests) */
    }
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [theme]);
}
