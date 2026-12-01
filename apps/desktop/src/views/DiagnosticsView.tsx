import React, { useId, useState } from "react";
import { Activity, AlertTriangle, CheckCircle2, Globe, Wifi } from "lucide-react";
import type {
  BrowserDnsFinding,
  CaptivePortalStatus,
  DeepProbeReport,
  Language,
  ResolverProfile,
} from "../types/ipc";
import type { Messages } from "../i18n/messages";

interface DiagnosticsViewProps {
  t: Messages;
  lang: Language;
  resolvers: ResolverProfile[];
  selectedResolverId: string;
  onSelectResolverId: (id: string) => void;
  deepReport: DeepProbeReport | null;
  probingDeep: boolean;
  onRunDeepProbe: (id: string, domains?: string[]) => void;
  browsers: BrowserDnsFinding[];
  auditingBrowsers: boolean;
  onRunBrowserAudit: () => void;
  captive: CaptivePortalStatus | null;
  checkingCaptive: boolean;
  onRunCaptiveCheck: () => void;
}

export const DiagnosticsView: React.FC<DiagnosticsViewProps> = ({
  t,
  lang,
  resolvers,
  selectedResolverId,
  onSelectResolverId,
  deepReport,
  probingDeep,
  onRunDeepProbe,
  browsers,
  auditingBrowsers,
  onRunBrowserAudit,
  captive,
  checkingCaptive,
  onRunCaptiveCheck,
}) => {
  const e2eTitleId = useId();
  const [customDomains, setCustomDomains] = useState("");

  const verdictStyle = (v: string) => {
    if (v === "ok") return { bg: "var(--success-bg)", fg: "var(--success)" };
    if (v === "geo-blocked403" || v === "timeout") {
      return { bg: "var(--warning-bg)", fg: "var(--warning)" };
    }
    return { bg: "var(--error-bg)", fg: "var(--error)" };
  };

  const formatVerdict = (v: string) => {
    switch (v) {
      case "ok":
        return "OK";
      case "geo-blocked403":
        return "geo-blocked (403)";
      case "cert-mismatch":
        return "cert mismatch";
      case "tls-reset":
        return "TLS reset";
      case "dns-failed":
        return "DNS failed";
      default:
        return v;
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-[19px] font-semibold tracking-tight m-0">{t.diagnostics.title}</h1>
        <p style={{ color: "var(--text-muted)" }} className="text-[12.5px] mt-1 mb-0">
          {t.diagnostics.subtitle}
        </p>
      </div>

      {/* E2E Deep Probe */}
      <section className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 id={e2eTitleId} className="text-[13px] font-semibold m-0 text-[var(--text-secondary)]">
            {t.diagnostics.e2eTitle}
          </h2>
          <div className="flex flex-wrap items-center gap-2">
            <select
              aria-label={t.diagnostics.selectResolver}
              value={selectedResolverId}
              onChange={(e) => onSelectResolverId(e.target.value)}
              className="dp-input h-8 w-56 text-[12.5px]"
            >
              {resolvers.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.name}
                </option>
              ))}
            </select>
            <input
              value={customDomains}
              onChange={(e) => setCustomDomains(e.target.value)}
              placeholder={t.diagnostics.extraDomainsPlaceholder}
              autoCorrect="off"
              autoCapitalize="none"
              spellCheck={false}
              className="dp-input h-8 w-52 text-[12px] mono block"
            />
            <button
              type="button"
              disabled={probingDeep}
              onClick={() => {
                const parsed = customDomains
                  .split(/[,\s]+/)
                  .map((s) => s.trim())
                  .filter(Boolean);
                onRunDeepProbe(selectedResolverId, parsed.length > 0 ? parsed : undefined);
              }}
              className="dp-btn dp-btn-primary h-8"
            >
              <Activity size={13} className={probingDeep ? "animate-pulse" : ""} />
              {t.diagnostics.runDeepProbe}
            </button>
          </div>
        </div>

        {deepReport ? (
          <div className="space-y-2">
            <div
              style={{ color: "var(--text-muted)" }}
              className="mono text-[11.5px] flex items-center gap-3"
            >
              <span className="font-semibold text-[var(--text-primary)]">
                {deepReport.resolverName}
              </span>
              <span>
                {deepReport.okCount}/{deepReport.totalCount} OK
              </span>
              <span>{deepReport.durationMs} ms</span>
            </div>

            <div
              tabIndex={0}
              role="region"
              aria-labelledby={e2eTitleId}
              className="dp-table-wrapper scroller"
            >
              <table className="dp-table">
                <thead>
                  <tr>
                    <th>{t.diagnostics.colDomain}</th>
                    <th>{t.diagnostics.colVerdict}</th>
                    <th>{t.diagnostics.colDnsMs}</th>
                    <th>{t.diagnostics.colTlsMs}</th>
                    <th>{t.diagnostics.colHttp}</th>
                    <th>{t.diagnostics.colIps}</th>
                  </tr>
                </thead>
                <tbody>
                  {deepReport.domains.map((d) => {
                    const st = verdictStyle(d.verdict);
                    return (
                      <tr key={d.domain}>
                        <th className="mono text-[12px] selectable">{d.domain}</th>
                        <td data-label={t.diagnostics.colVerdict}>
                          <span
                            className="dp-badge mono"
                            style={{ backgroundColor: st.bg, color: st.fg }}
                          >
                            {formatVerdict(d.verdict)}
                          </span>
                        </td>
                        <td data-label={t.diagnostics.colDnsMs} className="mono text-[12px]">
                          {d.dnsMs !== null ? `${Math.round(d.dnsMs)} ms` : "—"}
                        </td>
                        <td data-label={t.diagnostics.colTlsMs} className="mono text-[12px]">
                          {d.tlsHttpsMs !== null ? `${Math.round(d.tlsHttpsMs)} ms` : "—"}
                        </td>
                        <td data-label={t.diagnostics.colHttp} className="mono text-[12px]">
                          {d.httpStatus ?? "—"}
                        </td>
                        <td
                          data-label={t.diagnostics.colIps}
                          className="mono text-[11.5px] selectable text-[var(--text-muted)]"
                        >
                          {d.resolvedIpv4.slice(0, 2).join(", ") || "—"}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>
        ) : (
          <div className="dp-card p-5 text-[12.5px]" style={{ color: "var(--text-muted)" }}>
            {t.diagnostics.e2eEmptyHint}
          </div>
        )}
      </section>

      {/* Browser Secure DNS Auditor & Captive Portal */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-4">
        <section className="dp-card p-4 space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-[13px] font-semibold m-0 flex items-center gap-2">
              <Globe size={14} style={{ color: "var(--text-secondary)" }} />
              {t.diagnostics.browserTitle}
            </h2>
            <button
              type="button"
              disabled={auditingBrowsers}
              onClick={onRunBrowserAudit}
              className="dp-btn h-7.5 text-[12px]"
            >
              {t.diagnostics.runBrowserAudit}
            </button>
          </div>

          {browsers.length === 0 ? (
            <div style={{ color: "var(--text-muted)" }} className="text-[12.5px] py-2">
              {t.diagnostics.noBrowsers}
            </div>
          ) : (
            <div className="space-y-2">
              {browsers.map((b) => (
                <div
                  key={b.browser}
                  style={{
                    backgroundColor: "var(--surface-elevated)",
                    borderRadius: "var(--control-radius)",
                  }}
                  className="px-3 py-2.5 flex items-start justify-between gap-3"
                >
                  <div className="min-w-0">
                    <div className="font-semibold text-[12.5px]">{b.browser}</div>
                    <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] mt-0.5">
                      {lang === "ru" ? b.detailRu : b.detailEn}
                    </div>
                    {b.dohTemplate && (
                      <div
                        style={{ color: "var(--text-secondary)" }}
                        className="mono text-[11px] mt-1 truncate selectable"
                      >
                        {b.dohTemplate}
                      </div>
                    )}
                  </div>
                  <span
                    className="dp-badge shrink-0"
                    style={{
                      backgroundColor: b.bypassesSystemDns
                        ? "var(--warning-bg)"
                        : "var(--success-bg)",
                      color: b.bypassesSystemDns ? "var(--warning)" : "var(--success)",
                    }}
                  >
                    {b.bypassesSystemDns ? t.diagnostics.bypassesDns : t.diagnostics.followsOs}
                  </span>
                </div>
              ))}
            </div>
          )}
        </section>

        <section className="dp-card p-4 space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-[13px] font-semibold m-0 flex items-center gap-2">
              <Wifi size={14} style={{ color: "var(--text-secondary)" }} />
              {t.diagnostics.captiveTitle}
            </h2>
            <button
              type="button"
              disabled={checkingCaptive}
              onClick={onRunCaptiveCheck}
              className="dp-btn h-7.5 text-[12px]"
            >
              {t.diagnostics.runCaptiveCheck}
            </button>
          </div>

          {captive ? (
            <div
              style={{
                backgroundColor: captive.detected
                  ? "var(--warning-bg)"
                  : captive.online
                    ? "var(--success-bg)"
                    : "var(--error-bg)",
                borderRadius: "var(--control-radius)",
              }}
              className="p-3.5 space-y-1.5 text-[12.5px]"
            >
              <div
                className="font-semibold flex items-center gap-2"
                style={{
                  color: captive.detected
                    ? "var(--warning)"
                    : captive.online
                      ? "var(--success)"
                      : "var(--error)",
                }}
              >
                {captive.detected ? <AlertTriangle size={14} /> : <CheckCircle2 size={14} />}
                <span>
                  {captive.detected
                    ? "Captive Portal Detected"
                    : captive.online
                      ? "Direct Internet (NCSI OK)"
                      : "Offline / Blocked"}
                </span>
              </div>
              <div style={{ color: "var(--text-secondary)" }} className="text-[12px]">
                {captive.detail}
              </div>
              {captive.redirectUrl && (
                <div className="mono text-[11px] selectable">{captive.redirectUrl}</div>
              )}
            </div>
          ) : (
            <div style={{ color: "var(--text-muted)" }} className="text-[12.5px] py-2">
              {t.diagnostics.captiveEmptyHint}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
