import React from "react";
import {
  Activity,
  GitBranch,
  Globe,
  LayoutDashboard,
  Settings,
  ShieldCheck,
} from "lucide-react";
import type { Messages } from "../i18n/messages";

export type NavTab =
  | "overview"
  | "resolvers"
  | "split-dns"
  | "diagnostics"
  | "nrpt-backups"
  | "settings";

interface SidebarProps {
  activeTab: NavTab;
  onSelect: (tab: NavTab) => void;
  t: Messages;
  flaggedNrptCount: number;
  proxyRunning: boolean;
  activeResolverName: string | null;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelect,
  t,
  flaggedNrptCount,
  proxyRunning,
  activeResolverName,
}) => {
  const items: Array<{
    id: NavTab;
    label: string;
    icon: React.ReactNode;
    badge?: string | number;
    badgeTone?: "warn" | "ok";
  }> = [
    { id: "overview", label: t.nav.overview, icon: <LayoutDashboard size={15} /> },
    { id: "resolvers", label: t.nav.resolvers, icon: <Globe size={15} /> },
    {
      id: "split-dns",
      label: t.nav.splitDns,
      icon: <GitBranch size={15} />,
      badge: proxyRunning ? "ON" : undefined,
      badgeTone: "ok",
    },
    { id: "diagnostics", label: t.nav.diagnostics, icon: <Activity size={15} /> },
    {
      id: "nrpt-backups",
      label: t.nav.nrptBackups,
      icon: <ShieldCheck size={15} />,
      badge: flaggedNrptCount > 0 ? flaggedNrptCount : undefined,
      badgeTone: "warn",
    },
    { id: "settings", label: t.nav.settings, icon: <Settings size={15} /> },
  ];

  return (
    <aside
      style={{
        width: "var(--sidebar-width)",
        backgroundColor: "var(--sidebar-bg)",
        borderRight: "1px solid var(--sidebar-border)",
      }}
      className="flex flex-col h-full shrink-0"
    >
      {/* Brand header aligned to 52px topbar height */}
      <div
        data-tauri-drag-region
        style={{
          height: "var(--topbar-height)",
          borderBottom: "1px solid var(--sidebar-border)",
        }}
        className="dp-titlebar-drag flex items-center gap-2.5 px-4 shrink-0"
      >
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <rect
            x="1.5"
            y="1.5"
            width="21"
            height="21"
            rx="6"
            fill="var(--surface-bg)"
            stroke="var(--border-strong)"
            strokeWidth="1.2"
          />
          <path
            d="M12 5.8 17.4 9.5 12 13.2 6.6 9.5 12 5.8Z"
            stroke="var(--text-primary)"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
          <path
            d="M6.8 14.3 12 17.8l5.2-3.5"
            stroke="var(--text-muted)"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <circle cx="12" cy="9.5" r="1.6" fill="var(--accent)" />
        </svg>
        <div className="min-w-0">
          <div className="text-[13.5px] font-semibold tracking-tight leading-none">DNSPlane</div>
          <div
            style={{ color: "var(--sidebar-muted)" }}
            className="text-[10.5px] mt-1 truncate leading-none"
          >
            {t.appTagline}
          </div>
        </div>
      </div>

      {/* Navigation rail */}
      <nav aria-label="Main navigation" className="flex-1 p-2.5 space-y-0.5 overflow-y-auto scroller">
        {items.map((item) => {
          const isActive = activeTab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelect(item.id)}
              aria-current={isActive ? "page" : undefined}
              style={{
                backgroundColor: isActive ? "var(--sidebar-active)" : "transparent",
                color: isActive ? "var(--text-primary)" : "var(--sidebar-muted)",
                borderRadius: "var(--control-radius)",
              }}
              className="w-full flex items-center justify-between gap-2 px-2.5 h-8.5 text-[13px] font-medium cursor-pointer transition-colors hover:text-[var(--text-primary)] hover:bg-[var(--sidebar-hover)] border-0 text-left"
            >
              <span className="flex items-center gap-2.5 min-w-0">
                <span className="shrink-0 opacity-90">{item.icon}</span>
                <span className="truncate">{item.label}</span>
              </span>
              {item.badge !== undefined && (
                <span
                  style={{
                    backgroundColor:
                      item.badgeTone === "warn" ? "var(--warning-bg)" : "var(--success-bg)",
                    color: item.badgeTone === "warn" ? "var(--warning)" : "var(--success)",
                  }}
                  className="mono text-[10px] font-semibold px-1.5 py-0.5 rounded-full leading-none"
                >
                  {item.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      {/* Quiet footer */}
      <div
        style={{
          borderTop: "1px solid var(--sidebar-border)",
          color: "var(--sidebar-muted)",
        }}
        className="px-3.5 py-3 text-[11.5px] space-y-1.5"
      >
        <div className="flex items-center gap-2 min-w-0">
          <span
            className="status-dot"
            style={{
              backgroundColor: activeResolverName ? "var(--success)" : "var(--text-muted)",
            }}
          />
          <span className="truncate font-medium text-[var(--text-primary)]">
            {activeResolverName ?? "DHCP"}
          </span>
        </div>
        <div className="flex items-center justify-between text-[10.5px]">
          <span className="mono">v1.0.0</span>
          <span>Ctrl+K</span>
        </div>
      </div>
    </aside>
  );
};
