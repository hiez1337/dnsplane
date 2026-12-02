import React from "react";
import {
  Minus,
  Moon,
  PauseCircle,
  PlayCircle,
  RefreshCw,
  RotateCcw,
  PanelLeft,
  Square,
  Sun,
  X,
} from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Language } from "../types/ipc";
import type { Messages } from "../i18n/messages";
import { isTauriRuntime } from "../lib/tauriApi";
import { handleTitlebarPointerDown } from "../lib/windowDrag";

interface TopbarProps {
  t: Messages;
  lang: Language;
  onToggleLanguage: () => void;
  resolvedScheme: "dark" | "light";
  onToggleTheme: () => void;
  onToggleSidebar: () => void;
  compact: boolean;
  pageName: string;
  onRefresh: () => void;
  refreshing: boolean;
  vpnActive: boolean;
  proxyRunning: boolean;
  captivePaused: boolean;
  onToggleCaptivePause: () => void;
  onPanicReset: () => void;
  isElevated: boolean;
}

export const Topbar: React.FC<TopbarProps> = ({
  t,
  lang,
  onToggleLanguage,
  resolvedScheme,
  onToggleTheme,
  onToggleSidebar,
  compact,
  pageName,
  onRefresh,
  refreshing,
  vpnActive,
  proxyRunning,
  captivePaused,
  onToggleCaptivePause,
  onPanicReset,
  isElevated,
}) => {
  const handleMinimize = () => {
    if (isTauriRuntime()) void getCurrentWindow().minimize();
  };
  const handleMaximize = () => {
    if (isTauriRuntime()) void getCurrentWindow().toggleMaximize();
  };
  const handleClose = () => {
    if (isTauriRuntime()) void getCurrentWindow().close();
  };

  return (
    <header
      onPointerDown={(e) => handleTitlebarPointerDown(e)}
      style={{
        height: "var(--topbar-height)",
        backgroundColor: "var(--topbar-bg)",
        borderBottom: "1px solid var(--border-subtle)",
      }}
      className="flex items-center justify-between gap-3 px-4 shrink-0"
    >
      {/* Left: Command palette trigger & compact mode telemetry */}
      <div className="flex items-center gap-2.5 min-w-0">
        <button type="button" className="dp-btn dp-btn-ghost w-7.5 h-7.5 p-0" aria-expanded={!compact}
          onClick={onToggleSidebar} title={t.nav.toggle} aria-label={t.nav.toggle}>
          <PanelLeft size={16} />
        </button>
        <span className="dp-page-name">{pageName}</span>

        <span
          className="dp-badge"
          style={{
            backgroundColor: proxyRunning ? "var(--accent-subtle)" : "var(--surface-elevated)",
            color: proxyRunning ? "var(--info)" : "var(--text-secondary)",
          }}
        >
          <span
            className="status-dot"
            style={{ backgroundColor: proxyRunning ? "var(--accent)" : "var(--success)" }}
          />
          {proxyRunning ? t.topbar.modeSplit : t.topbar.modeNative}
        </span>

        <span
          className="dp-badge hidden xl:inline-flex"
          style={{
            backgroundColor: vpnActive ? "var(--warning-bg)" : "var(--surface-elevated)",
            color: vpnActive ? "var(--warning)" : "var(--text-muted)",
          }}
        >
          {vpnActive ? t.topbar.vpnOn : t.topbar.vpnOff}
        </span>

        <span
          className="dp-badge mono hidden 2xl:inline-flex"
          style={{
            backgroundColor: "var(--surface-elevated)",
            color: "var(--text-muted)",
          }}
        >
          {isElevated ? t.topbar.adminBadge : t.topbar.standardBadge}
        </span>
      </div>

      {/* Right: Quick safety controls, locale/theme, native window buttons */}
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={onToggleCaptivePause}
          className="dp-btn h-7.5 px-2.5 text-[12px]"
          style={
            captivePaused
              ? {
                  backgroundColor: "var(--warning-bg)",
                  color: "var(--warning)",
                  borderColor: "var(--warning)",
                }
              : undefined
          }
          title={captivePaused ? t.topbar.captiveResume : t.topbar.captivePause}
        >
          {captivePaused ? <PlayCircle size={13} /> : <PauseCircle size={13} />}
          <span className="hidden lg:inline">
            {captivePaused ? t.topbar.captiveResume : t.topbar.captivePause}
          </span>
        </button>

        <button
          type="button"
          onClick={onPanicReset}
          className="dp-btn dp-btn-danger h-7.5 px-2.5 text-[12px]"
          title={t.topbar.panicReset}
        >
          <RotateCcw size={13} />
          <span className="hidden lg:inline">{t.topbar.panicReset}</span>
        </button>

        <div
          style={{ backgroundColor: "var(--border-subtle)" }}
          className="w-px h-4 mx-1"
          aria-hidden="true"
        />

        <button
          type="button"
          onClick={onRefresh}
          disabled={refreshing}
          className="dp-btn dp-btn-ghost w-7.5 h-7.5 p-0"
          aria-label={t.topbar.refresh}
          title={t.topbar.refresh}
        >
          <RefreshCw size={14} className={refreshing ? "animate-spin" : ""} />
        </button>

        <button
          type="button"
          onClick={onToggleLanguage}
          className="dp-btn dp-btn-ghost h-7.5 px-2 mono text-[11px] font-semibold uppercase"
          title="Switch language (RU / EN)"
        >
          {lang}
        </button>

        <button
          type="button"
          onClick={onToggleTheme}
          className="dp-btn dp-btn-ghost w-7.5 h-7.5 p-0"
          aria-label={resolvedScheme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
          title={resolvedScheme === "dark" ? "Light theme" : "Dark theme"}
        >
          {resolvedScheme === "dark" ? <Sun size={14} /> : <Moon size={14} />}
        </button>

        {isTauriRuntime() && (
          <>
            <div
              style={{ backgroundColor: "var(--border-subtle)" }}
              className="w-px h-4 mx-1"
              aria-hidden="true"
            />
            <button
              type="button"
              onClick={handleMinimize}
              className="dp-btn dp-btn-ghost w-7.5 h-7.5 p-0"
              aria-label="Minimize"
            >
              <Minus size={13} />
            </button>
            <button
              type="button"
              onClick={handleMaximize}
              className="dp-btn dp-btn-ghost w-7.5 h-7.5 p-0"
              aria-label="Maximize"
            >
              <Square size={11} />
            </button>
            <button
              type="button"
              onClick={handleClose}
              className="dp-btn dp-btn-ghost w-7.5 h-7.5 p-0 hover:bg-[var(--error-bg)] hover:text-[var(--error)]"
              aria-label="Close"
            >
              <X size={14} />
            </button>
          </>
        )}
      </div>
    </header>
  );
};
