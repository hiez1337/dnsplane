import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { handleTitlebarDoubleClick, handleTitlebarPointerDown } from "../lib/windowDrag";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function createPointerEvent(
  type: "pointerdown" | "pointermove" | "pointerup",
  init: MouseEventInit = {},
): Event {
  // Per W3C Pointer Events spec (and Chromium/WebView2), pointerdown always has detail === 0
  const Ctor = typeof window.PointerEvent === "function" ? window.PointerEvent : MouseEvent;
  return new Ctor(type, { bubbles: true, cancelable: true, detail: 0, ...init });
}

describe("windowDrag", () => {
  it("initiates drag only while left button is held past threshold and toggles maximize on dblclick", () => {
    const onStartDrag = vi.fn();
    const onToggleMaximize = vi.fn();

    render(
      <div
        data-testid="titlebar"
        onPointerDown={(e) => handleTitlebarPointerDown(e, { onStartDrag })}
        onDoubleClick={(e) => handleTitlebarDoubleClick(e, { onToggleMaximize })}
      >
        <button type="button">Action</button>
      </div>,
    );

    const bar = screen.getByTestId("titlebar");
    const btn = screen.getByRole("button", { name: "Action" });

    // 1. Plain click without >=4px drag does NOT trigger drag
    fireEvent(bar, createPointerEvent("pointerdown", { button: 0, clientX: 100, clientY: 20 }));
    fireEvent(window, createPointerEvent("pointermove", { buttons: 1, clientX: 102, clientY: 21 }));
    fireEvent(window, createPointerEvent("pointerup"));
    expect(onStartDrag).not.toHaveBeenCalled();

    // 2. Moving without held left button (buttons: 0) does NOT trigger drag
    fireEvent(bar, createPointerEvent("pointerdown", { button: 0, clientX: 100, clientY: 20 }));
    fireEvent(window, createPointerEvent("pointermove", { buttons: 0, clientX: 120, clientY: 20 }));
    expect(onStartDrag).not.toHaveBeenCalled();

    // 3. Clicking or double-clicking an interactive child does NOT drag or maximize
    fireEvent(btn, createPointerEvent("pointerdown", { button: 0, clientX: 100, clientY: 20 }));
    fireEvent(window, createPointerEvent("pointermove", { buttons: 1, clientX: 130, clientY: 20 }));
    fireEvent(window, createPointerEvent("pointerup"));
    fireEvent.doubleClick(btn, { button: 0 });
    expect(onStartDrag).not.toHaveBeenCalled();
    expect(onToggleMaximize).not.toHaveBeenCalled();

    // 4. Holding left button and moving >=4px triggers drag once
    fireEvent(bar, createPointerEvent("pointerdown", { button: 0, clientX: 100, clientY: 20 }));
    fireEvent(window, createPointerEvent("pointermove", { buttons: 1, clientX: 106, clientY: 20 }));
    fireEvent(window, createPointerEvent("pointermove", { buttons: 1, clientX: 120, clientY: 20 }));
    expect(onStartDrag).toHaveBeenCalledTimes(1);

    // 5. Realistic dblclick on empty titlebar toggles maximize without starting drag
    fireEvent(bar, createPointerEvent("pointerdown", { button: 0, clientX: 100, clientY: 20 }));
    fireEvent(window, createPointerEvent("pointerup"));
    fireEvent(bar, createPointerEvent("pointerdown", { button: 0, clientX: 100, clientY: 20 }));
    fireEvent(window, createPointerEvent("pointerup"));
    fireEvent.doubleClick(bar, { button: 0, clientX: 100, clientY: 20 });
    expect(onToggleMaximize).toHaveBeenCalledTimes(1);
    expect(onStartDrag).toHaveBeenCalledTimes(1);
  });
});
