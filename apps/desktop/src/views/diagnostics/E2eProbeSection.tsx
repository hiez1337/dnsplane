import React, { useId, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowRight,
  Check,
  Globe,
  Info,
  Lock,
  Minus,
  Server,
  ShieldCheck,
  X,
} from "lucide-react";
import type { DeepDomainResult, DeepProbeReport, ResolverProfile } from "../../types/ipc";
import type { Messages } from "../../i18n/messages";
import { Select } from "../../components/Select";
import {
  DEFAULT_E2E_DOMAINS,
  type StageState,
  computeReportStats,
  formatVerdict,
  getPipelineStages,
  getStageTooltips,
  parseCustomDomains,
  stageStyle,
  verdictStyle,
} from "./probeHelpers";

function StageChip({ label, state, title }: { label: string; state: StageState; title?: string }) {
  const st = stageStyle(state);
  return (
    <span
      title={title}
      className="mono inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium whitespace-nowrap"
      style={{ backgroundColor: st.bg, color: st.fg }}
    >
      {state === "pass" && <Check size={10} />}
      {state === "warn" && <AlertTriangle size={10} />}
      {state === "fail" && <X size={10} />}
      {state === "skip" && <Minus size={10} />}
      {label}
    </span>
  );
}

interface E2eProbeSectionProps {
  t: Messages;
  resolvers: ResolverProfile[];
  resolverOptions: Array<{ value: string; label: string }>;
  selectedResolverId: string;
  onSelectResolverId: (id: string) => void;
  deepReport: DeepProbeReport | null;
  probingDeep: boolean;
  onRunDeepProbe: (id: string, domains?: string[]) => void;
}

export const E2eProbeSection: React.FC<E2eProbeSectionProps> = ({
  t,
  resolvers,
  resolverOptions,
  selectedResolverId,
  onSelectResolverId,
  deepReport,
  probingDeep,
  onRunDeepProbe,
}) => {
  const e2eTitleId = useId();
  const [customDomains, setCustomDomains] = useState("");
  const [expandedRowIps, setExpandedRowIps] = useState<Record<string, boolean>>({});

  const selectedResolver = useMemo(
    () => resolvers.find((r) => r.id === selectedResolverId) ?? null,
    [resolvers, selectedResolverId],
  );

  const parsedCustomDomains = useMemo(() => parseCustomDomains(customDomains), [customDomains]);

  const previewDomains = parsedCustomDomains.length > 0 ? parsedCustomDomains : DEFAULT_E2E_DOMAINS;

  const reportStats = useMemo(
    () => (deepReport ? computeReportStats(deepReport) : null),
    [deepReport],
  );

  const reportMatchesSelected = Boolean(deepReport && deepReport.resolverId === selectedResolverId);

  const reportResolver = useMemo(
    () => (deepReport ? (resolvers.find((r) => r.id === deepReport.resolverId) ?? null) : null),
    [deepReport, resolvers],
  );

  const renderDomainDetail = (d: DeepDomainResult) => {
    const showApiHint = d.verdict === "ok" && d.httpStatus !== null && d.httpStatus >= 400;
    if (!d.detail && !showApiHint) return null;
    return (
      <div
        className="text-[11px] font-normal mt-0.5 flex flex-wrap items-center gap-1.5"
        style={{ color: "var(--text-muted)" }}
      >
        {d.detail && (
          <span
            className="mono max-w-[380px] whitespace-normal break-words line-clamp-2 selectable"
            title={d.detail}
          >
            {d.detail}
          </span>
        )}
        {showApiHint && (
          <span
            className="px-1.5 py-0.5 rounded text-[10px]"
            style={{
              backgroundColor: "var(--surface-elevated)",
              color: "var(--text-secondary)",
            }}
          >
            {t.diagnostics.httpApiOkHint}
          </span>
        )}
      </div>
    );
  };

  return (
    <section className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <h2
            id={e2eTitleId}
            className="text-[13px] font-semibold m-0 text-[var(--text-secondary)]"
          >
            {t.diagnostics.e2eTitle}
          </h2>
          <span
            className="dp-badge text-[10.5px]"
            style={{
              backgroundColor: "var(--info-bg)",
              color: "var(--info)",
            }}
          >
            <ShieldCheck size={11} />
            {t.diagnostics.noOsChangeBadge}
          </span>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Select
            ariaLabel={t.diagnostics.selectResolver}
            value={selectedResolverId}
            options={resolverOptions}
            onChange={onSelectResolverId}
            className="h-8 w-56 text-[12.5px]"
          />
          <input
            aria-label={t.diagnostics.extraDomainsPlaceholder}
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
            disabled={probingDeep || !selectedResolverId}
            onClick={() => {
              onRunDeepProbe(
                selectedResolverId,
                parsedCustomDomains.length > 0 ? parsedCustomDomains : undefined,
              );
            }}
            className="dp-btn dp-btn-primary h-8"
          >
            <Activity size={13} className={probingDeep ? "animate-pulse" : ""} />
            {probingDeep ? t.diagnostics.probing : t.diagnostics.runDeepProbe}
          </button>
        </div>
      </div>

      {/* Visual 4-stage pipeline explanation */}
      <div className="dp-card p-3.5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="text-[12px] font-semibold flex items-center gap-1.5 text-[var(--text-primary)]">
            <Info size={13} style={{ color: "var(--info)" }} />
            <span>{t.diagnostics.howItWorksTitle}</span>
          </div>
          {selectedResolver && (
            <div
              className="mono text-[11px] flex flex-wrap items-center gap-1.5 selectable"
              style={{ color: "var(--text-muted)" }}
            >
              <span>{t.diagnostics.dohEndpointLabel}:</span>
              <span className="text-[var(--text-secondary)]">{selectedResolver.dohUrl}</span>
              {selectedResolver.ipv4.length > 0 && (
                <span title={selectedResolver.ipv4.join(", ")}>
                  ({selectedResolver.ipv4.slice(0, 2).join(", ")}
                  {selectedResolver.ipv4.length > 2 ? ` +${selectedResolver.ipv4.length - 2}` : ""})
                </span>
              )}
            </div>
          )}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-2">
          {[
            {
              key: "dns" as const,
              icon: Server,
              title: t.diagnostics.step1Title,
              desc: t.diagnostics.step1Desc,
            },
            {
              key: "ip" as const,
              icon: ShieldCheck,
              title: t.diagnostics.step2Title,
              desc: t.diagnostics.step2Desc,
            },
            {
              key: "tls" as const,
              icon: Lock,
              title: t.diagnostics.step3Title,
              desc: t.diagnostics.step3Desc,
            },
            {
              key: "http" as const,
              icon: Globe,
              title: t.diagnostics.step4Title,
              desc: t.diagnostics.step4Desc,
            },
          ].map((step) => {
            const Icon = step.icon;
            const passCount =
              reportMatchesSelected && reportStats && reportStats.count > 0
                ? reportStats.stagePass[step.key]
                : null;
            const totalCount = reportMatchesSelected && reportStats ? reportStats.count : null;
            const badgeTone =
              passCount === null || totalCount === null
                ? null
                : passCount === totalCount
                  ? { bg: "var(--success-bg)", fg: "var(--success)" }
                  : passCount > 0
                    ? { bg: "var(--warning-bg)", fg: "var(--warning)" }
                    : { bg: "var(--error-bg)", fg: "var(--error)" };
            return (
              <div
                key={step.key}
                className="px-2.5 py-2 space-y-1"
                style={{
                  backgroundColor: "var(--surface-elevated)",
                  borderRadius: "var(--control-radius)",
                }}
              >
                <div className="text-[11.5px] font-semibold flex items-center justify-between gap-1.5 text-[var(--text-primary)]">
                  <span className="flex items-center gap-1.5 min-w-0">
                    <Icon size={12} style={{ color: "var(--info)" }} className="shrink-0" />
                    <span className="truncate">{step.title}</span>
                  </span>
                  {badgeTone && passCount !== null && totalCount !== null && (
                    <span
                      className="mono px-1.5 py-0.5 rounded text-[10px] shrink-0"
                      style={{ backgroundColor: badgeTone.bg, color: badgeTone.fg }}
                    >
                      {passCount}/{totalCount}
                    </span>
                  )}
                </div>
                <div className="text-[11px] leading-snug" style={{ color: "var(--text-muted)" }}>
                  {step.desc}
                </div>
              </div>
            );
          })}
        </div>

        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <span style={{ color: "var(--text-muted)" }}>
            {t.diagnostics.targetDomainsLabel} ({previewDomains.length}):
          </span>
          {previewDomains.map((dom, idx) => (
            <span
              key={`${dom}-${idx}`}
              className="mono px-1.5 py-0.5 rounded text-[10.5px]"
              style={{
                backgroundColor: "var(--surface-elevated)",
                color: "var(--text-secondary)",
              }}
            >
              {dom}
            </span>
          ))}
        </div>
      </div>

      {/* Live probing banner */}
      {probingDeep && (
        <div
          className="dp-card px-4 py-3 flex items-center gap-2.5 text-[12px]"
          style={{
            backgroundColor: "var(--info-bg)",
            borderColor: "color-mix(in srgb, var(--info) 35%, transparent)",
            color: "var(--info)",
          }}
        >
          <Activity size={14} className="animate-pulse shrink-0" />
          <span>{t.diagnostics.probingHint}</span>
        </div>
      )}

      {deepReport && reportStats ? (
        <div className={`space-y-2.5 transition-opacity ${probingDeep ? "opacity-60" : ""}`}>
          {/* Summary card with visual segmented progress bar */}
          <div className="dp-card px-4 py-3 space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2 text-[12px]">
                <span className="font-semibold text-[var(--text-primary)]">
                  {deepReport.resolverName}
                </span>
                {(deepReport.dohUrl || reportResolver?.dohUrl) && (
                  <span
                    className="mono text-[11px] selectable"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {deepReport.dohUrl || reportResolver?.dohUrl}
                  </span>
                )}
                {deepReport.dohServerIp ? (
                  <span
                    className="dp-badge mono text-[10.5px]"
                    style={{
                      backgroundColor: "var(--surface-elevated)",
                      color: "var(--text-secondary)",
                    }}
                  >
                    {t.diagnostics.viaNode} {deepReport.dohServerIp}
                  </span>
                ) : (
                  reportStats.stagePass.dns === 0 &&
                  reportStats.count > 0 && (
                    <span
                      className="dp-badge text-[10.5px]"
                      style={{
                        backgroundColor: "var(--error-bg)",
                        color: "var(--error)",
                      }}
                    >
                      {t.diagnostics.dohNoAnswer}
                    </span>
                  )
                )}
              </div>

              <div className="mono text-[11.5px] flex flex-wrap items-center gap-2">
                <span
                  className="dp-badge"
                  style={{
                    backgroundColor:
                      deepReport.totalCount > 0 && deepReport.okCount === deepReport.totalCount
                        ? "var(--success-bg)"
                        : deepReport.okCount > 0 || reportStats.warn > 0
                          ? "var(--warning-bg)"
                          : "var(--error-bg)",
                    color:
                      deepReport.totalCount > 0 && deepReport.okCount === deepReport.totalCount
                        ? "var(--success)"
                        : deepReport.okCount > 0 || reportStats.warn > 0
                          ? "var(--warning)"
                          : "var(--error)",
                  }}
                >
                  {deepReport.okCount}/{deepReport.totalCount} OK
                </span>
                {reportStats.geoBlocked > 0 && (
                  <span
                    className="dp-badge"
                    style={{
                      backgroundColor: "var(--warning-bg)",
                      color: "var(--warning)",
                    }}
                  >
                    {reportStats.geoBlocked} {t.diagnostics.summaryGeoBlocked}
                  </span>
                )}
                {reportStats.timeouts > 0 && (
                  <span
                    className="dp-badge"
                    style={{
                      backgroundColor: "var(--warning-bg)",
                      color: "var(--warning)",
                    }}
                  >
                    {reportStats.timeouts} {t.diagnostics.summaryTimeout}
                  </span>
                )}
                {reportStats.fail > 0 && (
                  <span
                    className="dp-badge"
                    style={{
                      backgroundColor: "var(--error-bg)",
                      color: "var(--error)",
                    }}
                  >
                    {reportStats.fail} {t.diagnostics.summaryFailed}
                  </span>
                )}
                <span style={{ color: "var(--text-muted)" }}>{deepReport.durationMs} ms</span>
              </div>
            </div>

            {/* Segmented reachability bar */}
            <div
              className="h-1.5 w-full rounded-full overflow-hidden flex"
              style={{ backgroundColor: "var(--surface-elevated)" }}
              aria-hidden="true"
            >
              {reportStats.ok > 0 && (
                <div
                  style={{
                    width: `${(reportStats.ok / reportStats.total) * 100}%`,
                    backgroundColor: "var(--success)",
                  }}
                />
              )}
              {reportStats.warn > 0 && (
                <div
                  style={{
                    width: `${(reportStats.warn / reportStats.total) * 100}%`,
                    backgroundColor: "var(--warning)",
                  }}
                />
              )}
              {reportStats.fail > 0 && (
                <div
                  style={{
                    width: `${(reportStats.fail / reportStats.total) * 100}%`,
                    backgroundColor: "var(--error)",
                  }}
                />
              )}
            </div>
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
                  <th>{t.diagnostics.colPipeline}</th>
                  <th>{t.diagnostics.colVerdict}</th>
                  <th>{t.diagnostics.colDnsMs}</th>
                  <th>{t.diagnostics.colTlsMs}</th>
                  <th>{t.diagnostics.colIps}</th>
                </tr>
              </thead>
              <tbody>
                {deepReport.domains.map((d, idx) => {
                  const rowKey = `${deepReport.resolverId}-${deepReport.checkedAt}-${d.domain}-${idx}`;
                  const st = verdictStyle(d.verdict);
                  const stages = getPipelineStages(d.verdict);
                  const tips = getStageTooltips(d, stages, t);
                  const ipsExpanded = Boolean(expandedRowIps[rowKey]);
                  const visibleIps = ipsExpanded ? d.resolvedIpv4 : d.resolvedIpv4.slice(0, 2);
                  return (
                    <tr key={rowKey}>
                      <th>
                        <div className="mono text-[12px] selectable">{d.domain}</div>
                        {renderDomainDetail(d)}
                      </th>
                      <td data-label={t.diagnostics.colPipeline}>
                        <div className="inline-flex items-center gap-1 flex-nowrap">
                          <StageChip label="DNS" state={stages.dns} title={tips.dns} />
                          <ArrowRight size={10} style={{ color: "var(--text-muted)" }} />
                          <StageChip label="IP" state={stages.ip} title={tips.ip} />
                          <ArrowRight size={10} style={{ color: "var(--text-muted)" }} />
                          <StageChip label="TLS" state={stages.tls} title={tips.tls} />
                          <ArrowRight size={10} style={{ color: "var(--text-muted)" }} />
                          <StageChip
                            label={d.httpStatus !== null ? `${d.httpStatus}` : "HTTP"}
                            state={stages.http}
                            title={tips.http}
                          />
                        </div>
                      </td>
                      <td data-label={t.diagnostics.colVerdict}>
                        <span
                          className="dp-badge mono"
                          style={{ backgroundColor: st.bg, color: st.fg }}
                        >
                          {formatVerdict(d.verdict)}
                        </span>
                      </td>
                      <td
                        data-label={t.diagnostics.colDnsMs}
                        className="mono text-[12px] whitespace-nowrap"
                      >
                        {d.dnsMs !== null ? `${Math.round(d.dnsMs)} ms` : "—"}
                      </td>
                      <td
                        data-label={t.diagnostics.colTlsMs}
                        className="mono text-[12px] whitespace-nowrap"
                      >
                        {d.tlsHttpsMs !== null ? `${Math.round(d.tlsHttpsMs)} ms` : "—"}
                      </td>
                      <td
                        data-label={t.diagnostics.colIps}
                        className="mono text-[11.5px] selectable text-[var(--text-muted)]"
                      >
                        <div>
                          {visibleIps.length > 0
                            ? visibleIps.map((ip, ipIdx) => {
                                const isTested = d.connectedIp === ip;
                                return (
                                  <React.Fragment key={`${ip}-${ipIdx}`}>
                                    {ipIdx > 0 && ", "}
                                    <span
                                      className={
                                        isTested
                                          ? "text-[var(--text-primary)] font-medium"
                                          : undefined
                                      }
                                      title={isTested ? t.diagnostics.testedIpHint : undefined}
                                    >
                                      {ip}
                                    </span>
                                  </React.Fragment>
                                );
                              })
                            : "—"}
                          {d.resolvedIpv4.length > 2 && (
                            <button
                              type="button"
                              onClick={() =>
                                setExpandedRowIps((prev) => ({
                                  ...prev,
                                  [rowKey]: !prev[rowKey],
                                }))
                              }
                              title={d.resolvedIpv4.join(", ")}
                              style={{
                                backgroundColor: "var(--surface-elevated)",
                                color: "var(--info)",
                                border: "1px solid var(--border-subtle)",
                              }}
                              className="ml-1.5 px-1.5 py-0.5 rounded text-[10px] cursor-pointer align-middle"
                            >
                              {ipsExpanded ? "−" : `+${d.resolvedIpv4.length - 2} IP`}
                            </button>
                          )}
                        </div>
                        {d.resolvedIpv6.length > 0 && (
                          <div
                            className="text-[10px] mt-0.5"
                            title={d.resolvedIpv6.join(", ")}
                            style={{ color: "var(--text-muted)" }}
                          >
                            IPv6 ({d.resolvedIpv6.length})
                          </div>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          {/* Compact verdict legend */}
          <div className="dp-card px-4 py-3 space-y-2">
            <div className="text-[11.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
              {t.diagnostics.legendTitle}
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-x-4 gap-y-1 text-[11px]">
              {[
                { color: "var(--success)", text: t.diagnostics.legendOk },
                { color: "var(--warning)", text: t.diagnostics.legendGeoBlocked },
                { color: "var(--error)", text: t.diagnostics.legendSinkholed },
                { color: "var(--error)", text: t.diagnostics.legendTlsReset },
                { color: "var(--error)", text: t.diagnostics.legendCertMismatch },
                { color: "var(--warning)", text: t.diagnostics.legendTimeout },
                { color: "var(--error)", text: t.diagnostics.legendDnsFailed },
              ].map((item) => (
                <div
                  key={item.text}
                  className="flex items-start gap-2"
                  style={{ color: "var(--text-muted)" }}
                >
                  <span className="status-dot mt-1.5" style={{ backgroundColor: item.color }} />
                  <span>{item.text}</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      ) : !probingDeep ? (
        <div className="dp-card p-5 text-[12.5px]" style={{ color: "var(--text-muted)" }}>
          {t.diagnostics.e2eEmptyHint}
        </div>
      ) : null}
    </section>
  );
};
