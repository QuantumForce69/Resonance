import { renderHook } from "@testing-library/react";
import { useTheme } from "./theme";

const page = document.documentElement.dataset;

describe("useTheme", () => {
  it("keeps the style the window opened in until the settings arrive", () => {
    Object.assign(page, { theme: "light", look: "clay" });
    const { rerender } = renderHook(({ ui }) => useTheme(ui), { initialProps: { ui: undefined as Parameters<typeof useTheme>[0] } });
    expect({ ...page }).toMatchObject({ theme: "light", look: "clay" });
    rerender({ ui: { theme: "dark", look: "studio" } });
    expect({ ...page }).toMatchObject({ theme: "dark", look: "studio" });
  });
});
