import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, renderHook } from "@testing-library/react";
import { useTheme } from "../hooks/useTheme";

let matchesDark = true;
let mqListeners: Array<(e: MediaQueryListEvent) => void> = [];
let store = new Map<string, string>();

beforeEach(() => {
  store = new Map<string, string>();
  matchesDark = true;
  mqListeners = [];
  document.head.querySelector('meta[name="color-scheme"]')?.remove();

  vi.stubGlobal("localStorage", {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => {
      store.set(key, value);
    },
    removeItem: (key: string) => {
      store.delete(key);
    },
    clear: () => {
      store.clear();
    },
  });

  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query.includes("dark") ? matchesDark : !matchesDark,
    media: query,
    addEventListener: (_type: string, cb: (e: MediaQueryListEvent) => void) => {
      mqListeners.push(cb);
    },
    removeEventListener: (_type: string, cb: (e: MediaQueryListEvent) => void) => {
      mqListeners = mqListeners.filter((fn) => fn !== cb);
    },
  }));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("useTheme", () => {
  it("persists explicit theme overrides and updates color-scheme meta tag", () => {
    const { result } = renderHook(() => useTheme("dark"));
    expect(result.current.theme).toBe("dark");
    expect(result.current.resolvedScheme).toBe("dark");
    expect(document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]')?.content).toBe(
      "dark",
    );

    act(() => {
      result.current.setTheme("light");
    });
    expect(result.current.theme).toBe("light");
    expect(localStorage.getItem("color-scheme")).toBe("light");
    expect(document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]')?.content).toBe(
      "light",
    );

    act(() => {
      result.current.setTheme("system");
    });
    expect(result.current.theme).toBe("system");
    expect(localStorage.getItem("color-scheme")).toBeNull();
    expect(document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]')?.content).toBe(
      "light dark",
    );
  });

  it("returns the next ThemeMode from toggleQuickTheme and reverts to system when matching OS", () => {
    matchesDark = true;
    const { result } = renderHook(() => useTheme("dark"));

    let next1: string = "";
    act(() => {
      next1 = result.current.toggleQuickTheme();
    });
    expect(next1).toBe("light");
    expect(result.current.theme).toBe("light");
    expect(localStorage.getItem("color-scheme")).toBe("light");

    let next2: string = "";
    act(() => {
      next2 = result.current.toggleQuickTheme();
    });
    // Target is "dark", which matches OS scheme => reverts to "system"
    expect(next2).toBe("system");
    expect(result.current.theme).toBe("system");
    expect(localStorage.getItem("color-scheme")).toBeNull();
  });

  it("tracks OS scheme changes without deleting stored user override", () => {
    localStorage.setItem("color-scheme", "light");
    const { result } = renderHook(() => useTheme("dark"));
    expect(result.current.theme).toBe("light");
    expect(result.current.systemScheme).toBe("dark");

    act(() => {
      for (const listener of mqListeners) {
        listener({ matches: false } as MediaQueryListEvent);
      }
    });
    expect(result.current.systemScheme).toBe("light");
    expect(localStorage.getItem("color-scheme")).toBe("light");
  });
});
