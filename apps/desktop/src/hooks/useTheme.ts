import { useCallback, useEffect, useState } from "react";
import type { ThemeMode } from "../types/ipc";

const STORAGE_KEY = "color-scheme";

function getSystemScheme(): "dark" | "light" {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return "dark";
  }
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function readStoredTheme(): ThemeMode {
  try {
    const val = localStorage.getItem(STORAGE_KEY);
    if (val === "dark" || val === "light") return val;
  } catch {
    // Ignore restricted storage environments
  }
  return "system";
}

function applyMetaColorScheme(mode: ThemeMode): void {
  if (typeof document === "undefined") return;
  let meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  if (!meta) {
    meta = document.createElement("meta");
    meta.name = "color-scheme";
    document.head.appendChild(meta);
  }
  meta.content = mode === "system" ? "light dark" : mode;
}

/**
 * Implements modern-web-guidance `dark-mode-toggle`:
 * - Maps state to `<meta name="color-scheme">` (`light dark` | `light` | `dark`)
 * - Never removes stored override retroactively when OS scheme changes to match
 * - Quick 2-state toggle removes stored override when toggling back to match OS
 */
export function useTheme(initialFromSettings?: ThemeMode) {
  const [theme, setThemeState] = useState<ThemeMode>(() => {
    const stored = readStoredTheme();
    if (stored !== "system") return stored;
    return initialFromSettings ?? "system";
  });
  const [systemScheme, setSystemScheme] = useState<"dark" | "light">(getSystemScheme);

  const resolvedScheme: "dark" | "light" = theme === "system" ? systemScheme : theme;

  const setTheme = useCallback((next: ThemeMode) => {
    setThemeState(next);
    applyMetaColorScheme(next);
    try {
      if (next === "system") {
        localStorage.removeItem(STORAGE_KEY);
      } else {
        localStorage.setItem(STORAGE_KEY, next);
      }
    } catch {
      // Theme still applies to <meta> even when storage is blocked
    }
  }, []);

  // Two-state chrome quick toggle: selects opposite of currently rendered scheme,
  // reverts to system default if target matches system preference, and returns the new mode.
  const toggleQuickTheme = useCallback((): ThemeMode => {
    const currentRendered = theme === "system" ? getSystemScheme() : theme;
    const target: "dark" | "light" = currentRendered === "dark" ? "light" : "dark";
    const osScheme = getSystemScheme();
    const next: ThemeMode = target === osScheme ? "system" : target;
    setTheme(next);
    return next;
  }, [theme, setTheme]);

  useEffect(() => {
    applyMetaColorScheme(theme);
  }, [theme]);

  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onMqChange = (e: MediaQueryListEvent) => {
      // Only updates live OS indicator; never deletes stored override
      setSystemScheme(e.matches ? "dark" : "light");
    };
    const onStorage = (e: StorageEvent) => {
      if (e.key === STORAGE_KEY) {
        const next = e.newValue === "dark" || e.newValue === "light" ? e.newValue : "system";
        setThemeState(next);
        applyMetaColorScheme(next);
      }
    };
    mq.addEventListener("change", onMqChange);
    window.addEventListener("storage", onStorage);
    return () => {
      mq.removeEventListener("change", onMqChange);
      window.removeEventListener("storage", onStorage);
    };
  }, []);

  return { theme, systemScheme, resolvedScheme, setTheme, toggleQuickTheme };
}
