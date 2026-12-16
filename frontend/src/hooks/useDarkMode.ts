import { useSyncExternalStore } from "react";

export type Theme = "light" | "dark" | "system";

const listeners = new Set<() => void>();

function subscribe(callback: () => void) {
  listeners.add(callback);
  return () => {
    listeners.delete(callback);
  };
}

function getTheme(): Theme {
  const stored = localStorage.getItem("theme");
  return stored === "light" || stored === "dark" ? stored : "system";
}

function getIsDark() {
  return document.documentElement.classList.contains("dark");
}

function setTheme(theme: Theme) {
  if (theme === "system") localStorage.removeItem("theme");
  else localStorage.setItem("theme", theme);
  document.documentElement.classList.toggle(
    "dark",
    theme === "system"
      ? window.matchMedia("(prefers-color-scheme: dark)").matches
      : theme === "dark",
  );
  // Statusleiste (iOS/Android) folgt der App, nicht dem System.
  const color = getIsDark() ? "#0a0a0a" : "#eff0f2";
  document
    .querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')
    .forEach((meta) => (meta.content = color));
  listeners.forEach((listener) => listener());
}

// The inline script in app/layout.tsx sets the "dark" class before hydration.
// shortcut: "system" is resolved on load and on selection, add a matchMedia
// listener if it should follow OS changes while the app is open.
function useDarkMode() {
  const isDark = useSyncExternalStore(subscribe, getIsDark, () => false);
  const theme = useSyncExternalStore(subscribe, getTheme, () => "system");
  return { isDark, theme, setTheme };
}

export default useDarkMode;
