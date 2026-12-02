import type React from "react";
import { useMemo, useState } from "react";
import { Globe, Info, Lock, RotateCcw, ShieldCheck } from "lucide-react";
import type {
  BrowserDnsFinding,
  BrowserPolicyMode,
  Language,
  ResolverProfile,
} from "../../types/ipc";
import type { Messages } from "../../i18n/messages";
import { Select } from "../../components/Select";

interface BrowserAuditCardProps {
  t: Messages;
  lang: Language;
  resolvers: ResolverProfile[];
  resolverOptions: Array<{ value: string; label: string }>;
  selectedResolverId: string;
  browsers: BrowserDnsFinding[];
  auditingBrowsers: boolean;
  onRunBrowserAudit: () => void;
  browserPolicyBusyId: string | null;
  onSetBrowserPolicy: (browserId: string, mode: BrowserPolicyMode, resolverId?: string) => void;
}

export const BrowserAuditCard: React.FC<BrowserAuditCardProps> = ({
  t,
  lang,
  resolvers,
  resolverOptions,
  selectedResolverId,
  browsers,
  auditingBrowsers,
  onRunBrowserAudit,
  browserPolicyBusyId,
  onSetBrowserPolicy,
}) => {
  const [browserResolverId, setBrowserResolverId] = useState(selectedResolverId);

  const browserTargetResolver = useMemo(
    () =>
      resolvers.find((r) => r.id === browserResolverId) ??
      resolvers.find((r) => r.id === selectedResolverId) ??
      resolvers[0] ??
      null,
    [resolvers, browserResolverId, selectedResolverId],
  );

  return (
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
        <div className="space-y-2.5">
          {resolvers.length > 0 && (
            <div className="flex flex-wrap items-center justify-between gap-2 text-[11.5px]">
              <span style={{ color: "var(--text-muted)" }}>
                {t.diagnostics.browserTargetResolver}:
              </span>
              <Select
                ariaLabel={t.diagnostics.browserTargetResolver}
                value={browserTargetResolver?.id ?? ""}
                options={resolverOptions}
                onChange={setBrowserResolverId}
                className="h-7.5 w-56 text-[12px]"
              />
            </div>
          )}

          <div className="space-y-2">
            {browsers.map((b) => {
              const canManage = Boolean(b.canManagePolicy && b.browserId);
              const isBusy = Boolean(b.browserId && browserPolicyBusyId === b.browserId);
              return (
                <div
                  key={b.browserId || b.browser}
                  style={{
                    backgroundColor: "var(--surface-elevated)",
                    borderRadius: "var(--control-radius)",
                  }}
                  className="px-3 py-2.5 space-y-2"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="font-semibold text-[12.5px]">{b.browser}</span>
                        {b.policyScope ? (
                          <span
                            className="mono px-1.5 py-0.5 rounded text-[10px]"
                            style={{
                              backgroundColor: "var(--info-bg)",
                              color: "var(--info)",
                            }}
                          >
                            {t.diagnostics.browserPolicyScopePrefix}: {b.policyScope}
                          </span>
                        ) : (
                          <span
                            className="px-1.5 py-0.5 rounded text-[10px]"
                            style={{
                              backgroundColor: "var(--surface-bg)",
                              color: "var(--text-muted)",
                              border: "1px solid var(--border-subtle)",
                            }}
                          >
                            {t.diagnostics.browserSourceLocal}
                          </span>
                        )}
                      </div>
                      <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] mt-0.5">
                        {lang === "ru" ? b.detailRu : b.detailEn}
                      </div>
                      {b.dohTemplate && (
                        <div
                          style={{ color: "var(--text-secondary)" }}
                          className="mono text-[11px] mt-1 truncate selectable"
                          title={b.dohTemplate}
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

                  {canManage && b.browserId ? (
                    <div
                      className="flex flex-wrap items-center gap-1.5 pt-1.5"
                      style={{ borderTop: "1px solid var(--border-subtle)" }}
                    >
                      <button
                        type="button"
                        disabled={isBusy || !browserTargetResolver}
                        title={browserTargetResolver?.dohUrl}
                        onClick={() => {
                          if (browserTargetResolver && b.browserId) {
                            onSetBrowserPolicy(b.browserId, "apply-doh", browserTargetResolver.id);
                          }
                        }}
                        className="dp-btn dp-btn-primary h-7 px-2.5 text-[11.5px]"
                      >
                        <Lock size={11} />
                        {t.diagnostics.browserApplyDoh}
                      </button>
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() => {
                          if (b.browserId) {
                            onSetBrowserPolicy(b.browserId, "follow-system-dns");
                          }
                        }}
                        className="dp-btn h-7 px-2.5 text-[11.5px]"
                      >
                        <ShieldCheck size={11} />
                        {t.diagnostics.browserFollowOs}
                      </button>
                      <button
                        type="button"
                        disabled={isBusy || !b.policyScope}
                        title={!b.policyScope ? t.diagnostics.browserResetDisabledHint : undefined}
                        onClick={() => {
                          if (b.browserId) {
                            onSetBrowserPolicy(b.browserId, "reset-policy");
                          }
                        }}
                        className="dp-btn h-7 px-2.5 text-[11.5px]"
                      >
                        <RotateCcw size={11} />
                        {t.diagnostics.browserResetPolicy}
                      </button>
                    </div>
                  ) : (
                    <div className="text-[11px] pt-1" style={{ color: "var(--text-muted)" }}>
                      {t.diagnostics.browserPolicyUnsupported}
                    </div>
                  )}
                </div>
              );
            })}
          </div>

          <div
            className="text-[11px] leading-snug flex items-start gap-1.5"
            style={{ color: "var(--text-muted)" }}
          >
            <Info size={12} className="shrink-0 mt-0.5" style={{ color: "var(--info)" }} />
            <span>{t.diagnostics.browserPolicyHint}</span>
          </div>
        </div>
      )}
    </section>
  );
};
