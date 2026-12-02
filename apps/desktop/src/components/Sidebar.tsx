import React from "react";
import {
  Activity,
  GitBranch,
  Globe,
  LayoutDashboard,
  Search,
  Settings,
  ShieldCheck,
} from "lucide-react";
import type { Messages } from "../i18n/messages";
import { handleTitlebarDoubleClick, handleTitlebarPointerDown } from "../lib/windowDrag";

export type NavTab =
  | "overview"
  | "resolvers"
  | "split-dns"
  | "diagnostics"
  | "nrpt-backups"
  | "settings";

interface SidebarProps {
  compact: boolean;
  onSearch: () => void;
  activeTab: NavTab;
  onSelect: (tab: NavTab) => void;
  t: Messages;
  flaggedNrptCount: number;
  proxyRunning: boolean;
  activeResolverName: string | null;
  hasUpdate?: boolean;
}

export const Sidebar: React.FC<SidebarProps> = ({
  compact,
  onSearch,
  activeTab,
  onSelect,
  t,
  flaggedNrptCount,
  proxyRunning,
  activeResolverName,
  hasUpdate = false,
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
    {
      id: "settings",
      label: t.nav.settings,
      icon: <Settings size={15} />,
      badge: hasUpdate ? "NEW" : undefined,
      badgeTone: "ok",
    },
  ];

  return (
    <aside className="dp-sidebar" data-compact={compact}>
      <div
        className="dp-brand"
        onPointerDown={(e) => handleTitlebarPointerDown(e)}
        onDoubleClick={(e) => handleTitlebarDoubleClick(e)}
      >
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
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
        <strong className="rail-label">DNSPlane</strong>
      </div>
      <button
        type="button"
        onClick={onSearch}
        className="dp-search"
        title={t.nav.commands}
        aria-label={t.nav.commands}
      >
        <Search size={15} />
        <span className="rail-label">{t.nav.commands}</span>
        <kbd className="rail-label">Ctrl K</kbd>
      </button>
      <nav aria-label={t.nav.workspace} className="dp-navigation scroller">
        {items.map((item) => (
          <React.Fragment key={item.id}>
            {(item.id === "overview" || item.id === "diagnostics") && (
              <div className="dp-nav-heading">
                {item.id === "overview" ? t.nav.workspace : t.nav.tools}
              </div>
            )}
            <button
              type="button"
              className="dp-nav-row"
              onClick={() => onSelect(item.id)}
              title={item.label}
              aria-label={item.label}
              aria-current={activeTab === item.id ? "page" : undefined}
            >
              {item.icon}
              <span className="rail-label">{item.label}</span>
              {item.badge !== undefined && (
                <span className="dp-nav-count rail-label" data-tone={item.badgeTone}>
                  {item.badge}
                </span>
              )}
            </button>
          </React.Fragment>
        ))}
      </nav>
      <div className="dp-sidebar-profile" title={activeResolverName ?? "DHCP"}>
        <Globe size={16} />
        <div className="rail-label">
          <small>{t.overview.activeProfile}</small>
          <strong>{activeResolverName ?? "DHCP"}</strong>
        </div>
      </div>
    </aside>
  );
};
