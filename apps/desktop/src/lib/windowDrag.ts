import type React from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, isTauriRuntime } from "./tauriApi";

const DRAG_THRESHOLD_PX = 4;

const INTERACTIVE_SELECTOR =
  'button, a, input, select, textarea, [role="button"], [role="combobox"], [role="switch"], [data-no-drag]';

interface TitlebarDragOptions {
  onStartDrag?: () => void;
}

interface TitlebarDoubleClickOptions {
  onToggleMaximize?: () => void;
}

/**
 * Initiates Tauri window dragging only while the primary mouse button is held down and moved
 * past `DRAG_THRESHOLD_PX`. Avoids Tauri/Windows `data-tauri-drag-region` sticky-cursor bugs
 * when a quick click releases the mouse before Win32 enters its native move loop.
 */
export function handleTitlebarPointerDown(e: React.PointerEvent, opts?: TitlebarDragOptions): void {
  if (e.button !== 0) return;

  const target = e.target as HTMLElement | null;
  if (target?.closest(INTERACTIVE_SELECTOR)) return;

  const startDrag = opts?.onStartDrag ?? (() => void api.startWindowDrag());
  const startX = e.clientX;
  const startY = e.clientY;
  let finished = false;

  const cleanup = () => {
    if (finished) return;
    finished = true;
    window.removeEventListener("pointermove", onPointerMove, true);
    window.removeEventListener("pointerup", cleanup, true);
    window.removeEventListener("pointercancel", cleanup, true);
    window.removeEventListener("blur", cleanup);
  };

  const onPointerMove = (moveEvent: PointerEvent) => {
    if (finished) return;
    if ((moveEvent.buttons & 1) === 0) {
      cleanup();
      return;
    }
    if (Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY) >= DRAG_THRESHOLD_PX) {
      cleanup();
      startDrag();
    }
  };

  window.addEventListener("pointermove", onPointerMove, true);
  window.addEventListener("pointerup", cleanup, true);
  window.addEventListener("pointercancel", cleanup, true);
  window.addEventListener("blur", cleanup);
}

/**
 * Handles double-clicking empty titlebar space to toggle window maximize.
 * Uses `dblclick` rather than `pointerdown` because `PointerEvent.detail` is always 0
 * in Chromium/WebView2 per the W3C Pointer Events specification.
 */
export function handleTitlebarDoubleClick(
  e: React.MouseEvent,
  opts?: TitlebarDoubleClickOptions,
): void {
  if (e.button !== 0) return;

  const target = e.target as HTMLElement | null;
  if (target?.closest(INTERACTIVE_SELECTOR)) return;

  const toggleMax =
    opts?.onToggleMaximize ??
    (() => {
      if (isTauriRuntime()) void getCurrentWindow().toggleMaximize();
    });
  toggleMax();
}
