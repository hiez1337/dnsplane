import React, { useId } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Eye,
  Play,
  Server,
  Shield,
  ShieldAlert,
  Trash2,
} from "lucide-react";
import type {
  ApplyOutcome,
  FullStatusPayload,
  Language,
  ResolverProfile,
} from "../types/ipc";
import type { Messages } from "../i18n/messages";
import { ProviderIcon } from "../components/ProviderIcon";

interface OverviewViewProps {
  t: Messages;
  lang: Language;
  status: FullStatusPayload;
  resolvers: ResolverProfile[];
  busyId: string | null;
  dryRunPreview: ApplyOutcome | null;
  onDismissPreview: () => void;
  onApplyResolver: (id: string, dryRun?: boolean) => void;
  onInstallService: () => void;
  onUninstallService: () => void;
  onResumeCaptive: () => void;
}

export const OverviewView: React.FC<OverviewViewProps> = ({
  t,
  lang,
  status,
  resolvers,
  busyId,
  dryRunPreview,
  onDismissPreview,
  onApplyResolver,
  onInstallService,
  onUninstallService,
  onResumeCaptive,
}) => {
  const tableCaptionId = useId();
  const activeProfile =
    resolvers.find((r) => r.id === status.settings.activeResolverId) ?? null;

  const quickList = status.settings.favoriteResolverIds
    .map((id) => resolvers.find((r) => r.id === id))
    .filter((r): r is ResolverProfile => Boolean(r));

  const fallbackQuick = quickList.length > 0 ? quickList : resolvers.slice(0, 4);

  return (
    <div className="space-y-6">
      {/* Page header */}
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-[19px] font-semibold tracking-tight m-0">{t.overview.title}</h1>
          <p style={{ color: "var(--text-muted)" }} className="text-[12.5px] mt-1 mb-0">
            {t.overview.subtitle}
          </p>
        </div>
        <div
          style={{ color: "var(--text-muted)" }}
          className="mono text-[11.5px] flex items-center gap-2"
        >
          <span>
            {status.network.windows.productName} {status.network.windows.displayVersion}
          </span>
          <span>·</span>
          <span>Build {status.network.windows.buildNumber}</span>
        </div>
      </div>

      {/* Captive portal pause banner */}
      {status.captivePaused && (
        <div
          style={{
            backgroundColor: "var(--warning-bg)",
            border: "1px solid color-mix(in srgb, var(--warning) 45%, transparent)",
            color: "var(--warning)",
            borderRadius: "var(--control-radius)",
          }}
          className="flex items-center justify-between gap-3 px-4 py-3 text-[12.5px]"
        >
          <span className="flex items-center gap-2 font-medium">
            <AlertTriangle size={15} />
            {t.overview.captiveBanner}
          </span>
          <button type="button" onClick={onResumeCaptive} className="dp-btn h-7 text-[12px]">
            {t.topbar.captiveResume}
          </button>
        </div>
      )}

      {/* Dry-run preview banner */}
      {dryRunPreview && (
        <div
          style={{
            backgroundColor: "var(--info-bg)",
            border: "1px solid color-mix(in srgb, var(--info) 40%, transparent)",
            borderRadius: "var(--control-radius)",
          }}
          className="p-4 space-y-2.5"
        >
          <div className="flex items-center justify-between">
            <span
              style={{ color: "var(--info)" }}
              className="text-[12.5px] font-semibold flex items-center gap-2"
            >
              <Eye size={14} />
              {t.overview.previewBannerTitle}
            </span>
            <button
              type="button"
              onClick={onDismissPreview}
              className="dp-btn dp-btn-ghost h-6 px-2 text-[11px]"
            >
              ×
            </button>
          </div>
          <div className="space-y-1.5 text-[12px] mono">
            {dryRunPreview.warnings.map((warning) => <p key={warning}>{warning}</p>)}
            {dryRunPreview.actions.map((act) => (
              <div
                key={act.interfaceGuid}
                style={{ color: "var(--text-secondary)" }}
                className="flex flex-wrap gap-x-3 gap-y-0.5"
              >
                <span className="font-semibold text-[var(--text-primary)]">{act.adapterName}</span>
                <span>IPv4 → {act.targetIpv4.join(", ") || "DHCP"}</span>
                {act.targetIpv6.length > 0 && <span>IPv6 → {act.targetIpv6.join(", ")}</span>}
                {act.dohTemplate && <span>DoH → {act.dohTemplate}</span>}
                {act.dohFlags !== null && <span>DohFlags={act.dohFlags}</span>}
              </div>
            ))}
          </div>
        </div>
      )}

      {/* 4 Quiet monochrome KPI cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-3">
        <div className="dp-card p-4 space-y-2">
          <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] font-medium">
            {t.overview.activeProfile}
          </div>
          <div className="flex items-center gap-2.5 min-w-0">
            {activeProfile && <ProviderIcon iconId={activeProfile.iconId} size={22} />}
            <span className="text-[14.5px] font-semibold truncate">
              {activeProfile ? activeProfile.name : t.overview.noProfile}
            </span>
          </div>
          <div style={{ color: "var(--text-muted)" }} className="mono text-[11px] truncate">
            {activeProfile ? activeProfile.dohUrl : `${status.doh.ipv4Templates} IPv4 · ${status.doh.ipv6Templates} IPv6 DoH`}
          </div>
        </div>

        <div className="dp-card p-4 space-y-2">
          <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] font-medium">
            {t.overview.dohStatus}
          </div>
          <div className="flex items-center gap-2">
            <Shield size={16} style={{ color: "var(--success)" }} />
            <span className="text-[14px] font-semibold">
              {status.settings.encryptedOnlyDoh
                ? t.overview.encryptedOnly
                : t.overview.autoFallback}
            </span>
          </div>
          <div style={{ color: "var(--text-muted)" }} className="mono text-[11px]">
            Win11 Native DoH: {status.network.windows.supportsNativeDoh ? "Ready" : "Legacy OS"}
          </div>
        </div>

        <div className="dp-card p-4 space-y-2">
          <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] font-medium">
            {t.overview.vpnStatus}
          </div>
          <div className="flex items-center gap-2">
            <span
              className="status-dot"
              style={{
                backgroundColor: status.network.vpn.active
                  ? "var(--warning)"
                  : "var(--success)",
              }}
            />
            <span className="text-[14px] font-semibold">
              {status.network.vpn.active
                ? `${t.topbar.vpnOn} (${status.network.vpn.adapters.join(", ")})`
                : t.topbar.vpnOff}
            </span>
          </div>
          <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] leading-snug">
            {status.network.vpn.active
              ? t.overview.vpnDetectedDesc
              : t.overview.directConnDesc}
          </div>
        </div>

        <div className="dp-card p-4 space-y-2">
          <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] font-medium">
            {t.overview.ipv6Guard}
          </div>
          <div className="flex items-center gap-2">
            {status.network.ipv6Leak.hasLeakRisk ? (
              <ShieldAlert size={16} style={{ color: "var(--warning)" }} />
            ) : (
              <CheckCircle2 size={16} style={{ color: "var(--success)" }} />
            )}
            <span className="text-[14px] font-semibold">
              {status.network.ipv6Leak.hasLeakRisk
                ? t.overview.ipv6LeakWarn
                : t.overview.ipv6Protected}
            </span>
          </div>
          <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] leading-snug">
            {lang === "ru"
              ? status.network.ipv6Leak.detailRu
              : status.network.ipv6Leak.detailEn}
          </div>
        </div>
      </div>

      {/* Quick switch strip */}
      <section className="space-y-2.5">
        <h2 className="text-[13px] font-semibold tracking-tight m-0 text-[var(--text-secondary)]">
          {t.overview.quickSwitch}
        </h2>
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-3">
          {fallbackQuick.map((r) => {
            const isActive = status.settings.activeResolverId === r.id;
            const isBusy = busyId === r.id;
            return (
              <div
                key={r.id}
                className="dp-card p-3.5 flex flex-col justify-between gap-3"
                style={
                  isActive
                    ? { borderColor: "var(--accent)", backgroundColor: "var(--surface-bg)" }
                    : undefined
                }
              >
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0">
                      <ProviderIcon iconId={r.iconId} size={20} />
                      <span className="font-semibold text-[13px] truncate">{r.name}</span>
                    </div>
                    {isActive && (
                      <span
                        className="dp-badge"
                        style={{
                          backgroundColor: "var(--success-bg)",
                          color: "var(--success)",
                        }}
                      >
                        {t.resolvers.active}
                      </span>
                    )}
                  </div>
                  <p
                    style={{ color: "var(--text-muted)" }}
                    className="text-[11.5px] m-0 line-clamp-2"
                  >
                    {lang === "ru" ? r.summaryRu : r.summaryEn}
                  </p>
                </div>

                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={() => onApplyResolver(r.id, false)}
                    className={`dp-btn flex-1 h-7.5 text-[12px] ${isActive ? "" : "dp-btn-primary"}`}
                  >
                    <Play size={12} />
                    {t.overview.applyBtn}
                  </button>
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={() => onApplyResolver(r.id, true)}
                    className="dp-btn h-7.5 px-2.5 text-[11.5px]"
                    title={t.overview.dryRunBtn}
                  >
                    <Eye size={12} />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Active adapters table */}
      <section className="space-y-2.5">
        <h2
          id={tableCaptionId}
          className="text-[13px] font-semibold tracking-tight m-0 text-[var(--text-secondary)]"
        >
          {t.overview.adaptersTitle}
        </h2>
        <div
          tabIndex={0}
          role="region"
          aria-labelledby={tableCaptionId}
          className="dp-table-wrapper scroller"
        >
          <table className="dp-table">
            <thead>
              <tr>
                <th>{t.overview.colAdapter}</th>
                <th>{t.overview.colRole}</th>
                <th>{t.overview.colIpv4}</th>
                <th>{t.overview.colIpv6}</th>
                <th>{t.overview.colDoh}</th>
              </tr>
            </thead>
            <tbody>
              {status.network.adapters.map((ad) => {
                const flags = Object.values(ad.dohFlags);
                const hasEncrypted = flags.some((f) => f === 9);
                const hasAuto = flags.some((f) => f === 1);
                return (
                  <tr key={ad.interfaceGuid}>
                    <th>
                      <div className="text-[13px] font-medium">{ad.name}</div>
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-[11px] font-normal truncate max-w-60"
                      >
                        {ad.description}
                      </div>
                    </th>
                    <td data-label={t.overview.colRole}>
                      <span
                        className="dp-badge"
                        style={{
                          backgroundColor: ad.isVpn
                            ? "var(--warning-bg)"
                            : "var(--surface-elevated)",
                          color: ad.isVpn ? "var(--warning)" : "var(--text-secondary)",
                        }}
                      >
                        {ad.isVpn ? "VPN / TUN" : "Physical"}
                      </span>
                    </td>
                    <td data-label={t.overview.colIpv4} className="mono text-[12px] selectable">
                      {ad.ipv4Dns.length > 0
                        ? ad.ipv4Dns.join(", ")
                        : ad.ipv4Dhcp
                          ? "DHCP"
                          : "—"}
                    </td>
                    <td data-label={t.overview.colIpv6} className="mono text-[12px] selectable">
                      {ad.ipv6Dns.length > 0
                        ? ad.ipv6Dns.join(", ")
                        : ad.ipv6Dhcp
                          ? "DHCP"
                          : "—"}
                    </td>
                    <td data-label={t.overview.colDoh}>
                      <span
                        className="dp-badge mono"
                        style={{
                          backgroundColor: hasEncrypted
                            ? "var(--success-bg)"
                            : hasAuto
                              ? "var(--info-bg)"
                              : "var(--surface-elevated)",
                          color: hasEncrypted
                            ? "var(--success)"
                            : hasAuto
                              ? "var(--info)"
                              : "var(--text-muted)",
                        }}
                      >
                        {hasEncrypted ? "DoH (9)" : hasAuto ? "DoH (1)" : "Plain"}
                      </span>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </section>

      {/* Optional Windows Service card */}
      <section className="dp-card p-4 flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1 max-w-2xl">
          <div className="flex items-center gap-2">
            <Server size={15} style={{ color: "var(--text-secondary)" }} />
            <span className="text-[13.5px] font-semibold">{t.overview.serviceCardTitle}</span>
            <span
              className="dp-badge"
              style={{
                backgroundColor: status.service.running
                  ? "var(--success-bg)"
                  : "var(--surface-elevated)",
                color: status.service.running ? "var(--success)" : "var(--text-muted)",
              }}
            >
              {status.service.running
                ? t.overview.serviceRunning
                : status.service.installed
                  ? t.overview.serviceStopped
                  : t.overview.serviceNotInstalled}
            </span>
          </div>
          <p style={{ color: "var(--text-muted)" }} className="text-[12px] m-0">
            {t.overview.serviceDesc}
          </p>
        </div>

        <div className="flex items-center gap-2">
          {!status.service.installed ? (
            <button type="button" onClick={onInstallService} className="dp-btn dp-btn-primary">
              {t.overview.installService}
            </button>
          ) : (
            <button type="button" onClick={onUninstallService} className="dp-btn dp-btn-danger">
              <Trash2 size={13} />
              {t.overview.uninstallService}
            </button>
          )}
        </div>
      </section>
    </div>
  );
};
