import type React from "react";
import { useState } from "react";
import { AlertCircle, Pause, Play, Plus, Save, Square, Trash2 } from "lucide-react";
import type {
  FullStatusPayload,
  QueryLogPayload,
  ResolverProfile,
  SplitDnsRule,
} from "../types/ipc";
import type { Messages } from "../i18n/messages";
import { Select } from "../components/Select";
import { Switch } from "../components/Switch";

interface SplitDnsViewProps {
  t: Messages;
  status: FullStatusPayload;
  resolvers: ResolverProfile[];
  rules: SplitDnsRule[];
  queryLog: QueryLogPayload;
  onSaveRules: (rules: SplitDnsRule[]) => Promise<void>;
  onSaveError: (message: string) => void;
  onStartProxy: () => Promise<void>;
  onStopProxy: () => Promise<void>;
  onToggleLogPause: (paused: boolean) => Promise<void>;
  onClearLog: () => Promise<void>;
}

const QTYPE_LABELS: Record<number, string> = {
  1: "A",
  28: "AAAA",
  5: "CNAME",
  16: "TXT",
  64: "SVCB",
  65: "HTTPS",
};

export const SplitDnsView: React.FC<SplitDnsViewProps> = ({
  t,
  status,
  resolvers,
  rules,
  queryLog,
  onSaveRules,
  onSaveError,
  onStartProxy,
  onStopProxy,
  onToggleLogPause,
  onClearLog,
}) => {
  const [draft, setDraft] = useState<SplitDnsRule[]>(rules);
  const [domainText, setDomainText] = useState<Record<string, string>>(() =>
    Object.fromEntries(rules.map((r) => [r.id, r.domains.join(", ")])),
  );
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);

  const activeDraft = dirty ? draft : rules;
  const activeDomainText = dirty
    ? domainText
    : Object.fromEntries(rules.map((r) => [r.id, r.domains.join(", ")]));

  const proxyRunning = Boolean(status.proxyStats?.running);

  const updateRule = (idx: number, patch: Partial<SplitDnsRule>) => {
    setDraft(activeDraft.map((r, i) => (i === idx ? { ...r, ...patch } : r)));
    if (!dirty) {
      setDomainText(activeDomainText);
    }
    setDirty(true);
  };

  const addRule = () => {
    const newId = `rule-${Date.now()}`;
    setDraft([
      ...activeDraft,
      {
        id: newId,
        name: t.splitDns.defaultRuleName,
        enabled: true,
        domains: ["example.com"],
        primaryResolverId: resolvers[0]?.id ?? "cloudflare",
        fallbackResolverIds: ["cloudflare"],
        blockAaaa: false,
        stripHttpsSvcb: false,
        builtin: false,
      },
    ]);
    setDomainText({ ...activeDomainText, [newId]: "example.com" });
    setDirty(true);
  };

  const removeRule = (idx: number) => {
    const removed = activeDraft[idx];
    setDraft(activeDraft.filter((_, i) => i !== idx));
    if (removed) {
      const next = { ...activeDomainText };
      delete next[removed.id];
      setDomainText(next);
    } else if (!dirty) {
      setDomainText(activeDomainText);
    }
    setDirty(true);
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      const normalized = activeDraft.map((r) => ({
        ...r,
        domains: (activeDomainText[r.id] ?? r.domains.join(", "))
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean),
      }));
      await onSaveRules(normalized);
      setDraft(normalized);
      setDomainText(Object.fromEntries(normalized.map((r) => [r.id, r.domains.join(", ")])));
      setDirty(false);
    } catch (error) {
      onSaveError(String(error));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-6">
      {/* Header & start/stop bar */}
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-[19px] font-semibold tracking-tight m-0">{t.splitDns.title}</h1>
          <p style={{ color: "var(--text-muted)" }} className="text-[12.5px] mt-1 mb-0">
            {t.splitDns.subtitle}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <span
            className="dp-badge"
            style={{
              backgroundColor: proxyRunning ? "var(--success-bg)" : "var(--surface-elevated)",
              color: proxyRunning ? "var(--success)" : "var(--text-muted)",
            }}
          >
            <span
              className="status-dot"
              style={{ backgroundColor: proxyRunning ? "var(--success)" : "var(--text-muted)" }}
            />
            {proxyRunning
              ? `${t.splitDns.proxyOnline} (${status.proxyStats?.listenAddr})`
              : t.splitDns.proxyOffline}
          </span>

          {proxyRunning ? (
            <button type="button" onClick={onStopProxy} className="dp-btn dp-btn-danger">
              <Square size={12} />
              {t.splitDns.stopProxy}
            </button>
          ) : (
            <button
              type="button"
              disabled={!status.service.pipeReachable}
              onClick={onStartProxy}
              className="dp-btn dp-btn-primary"
            >
              <Play size={12} />
              {t.splitDns.startProxy}
            </button>
          )}
        </div>
      </div>

      {!status.service.pipeReachable && (
        <div
          style={{
            backgroundColor: "var(--surface-elevated)",
            border: "1px solid var(--border-subtle)",
            borderRadius: "var(--control-radius)",
            color: "var(--text-secondary)",
          }}
          className="px-4 py-3 text-[12.5px] flex items-center gap-2.5"
        >
          <AlertCircle size={15} style={{ color: "var(--info)" }} />
          <span>{t.splitDns.installRequired}</span>
        </div>
      )}

      {/* Telemetry strip when proxy is running */}
      {status.proxyStats && (
        <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
          {[
            [t.splitDns.statsQueries, status.proxyStats.totalQueries],
            [t.splitDns.statsCache, status.proxyStats.cacheHits],
            [t.splitDns.statsRules, status.proxyStats.ruleMatches],
            [t.splitDns.statsSuppressed, status.proxyStats.suppressedAaaaOrQuic],
          ].map(([label, val]) => (
            <div key={String(label)} className="dp-card p-3.5">
              <div style={{ color: "var(--text-muted)" }} className="text-[11px] font-medium">
                {label}
              </div>
              <div className="mono text-[18px] font-semibold mt-1">{val}</div>
            </div>
          ))}
        </div>
      )}

      {/* Rules editor */}
      <section className="space-y-3">
        <div className="flex items-center justify-between gap-2">
          <h2 className="text-[13px] font-semibold m-0 text-[var(--text-secondary)]">
            {t.splitDns.rulesTitle}
          </h2>
          <div className="flex items-center gap-2">
            <button type="button" onClick={addRule} className="dp-btn h-7.5 text-[12px]">
              <Plus size={13} />
              {t.splitDns.addRule}
            </button>
            <button
              type="button"
              disabled={!dirty || saving}
              onClick={handleSave}
              className="dp-btn dp-btn-primary h-7.5 text-[12px]"
            >
              <Save size={13} />
              {t.splitDns.saveRules}
            </button>
          </div>
        </div>

        <div className="space-y-2.5">
          {activeDraft.map((rule, idx) => (
            <div key={rule.id} className="dp-card p-4 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2.5 flex-1 min-w-52">
                  <Switch
                    size="sm"
                    checked={rule.enabled}
                    onChange={(next) => updateRule(idx, { enabled: next })}
                    ariaLabel={rule.name}
                  />
                  <input
                    aria-label={t.splitDns.ruleNameAria}
                    value={rule.name}
                    onChange={(e) => updateRule(idx, { name: e.target.value })}
                    className="dp-input h-8 font-medium max-w-xs"
                  />
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <Select
                    ariaLabel={rule.name}
                    value={rule.primaryResolverId}
                    options={resolvers.map((r) => ({ value: r.id, label: r.name }))}
                    onChange={(nextId) => updateRule(idx, { primaryResolverId: nextId })}
                    className="h-8 w-48 text-[12px]"
                  />

                  <div
                    onClick={() => updateRule(idx, { blockAaaa: !rule.blockAaaa })}
                    className="inline-flex items-center gap-1.5 text-[12px] text-[var(--text-secondary)] cursor-pointer px-2 select-none"
                  >
                    <Switch
                      size="sm"
                      checked={rule.blockAaaa}
                      onChange={(next) => updateRule(idx, { blockAaaa: next })}
                      ariaLabel={`${rule.name}: ${t.splitDns.blockAaaa}`}
                    />
                    <span>{t.splitDns.blockAaaa}</span>
                  </div>

                  <div
                    onClick={() => updateRule(idx, { stripHttpsSvcb: !rule.stripHttpsSvcb })}
                    className="inline-flex items-center gap-1.5 text-[12px] text-[var(--text-secondary)] cursor-pointer px-2 select-none"
                  >
                    <Switch
                      size="sm"
                      checked={rule.stripHttpsSvcb}
                      onChange={(next) => updateRule(idx, { stripHttpsSvcb: next })}
                      ariaLabel={`${rule.name}: ${t.splitDns.stripQuic}`}
                    />
                    <span>{t.splitDns.stripQuic}</span>
                  </div>

                  {!rule.builtin && (
                    <button
                      type="button"
                      onClick={() => removeRule(idx)}
                      aria-label={`${t.splitDns.deleteRule}: ${rule.name}`}
                      title={t.splitDns.deleteRule}
                      className="dp-btn dp-btn-danger h-8 px-2"
                    >
                      <Trash2 size={12} />
                    </button>
                  )}
                </div>
              </div>

              <input
                aria-label={`${t.splitDns.ruleDomainsAria}: ${rule.name}`}
                value={activeDomainText[rule.id] ?? rule.domains.join(", ")}
                onChange={(e) => {
                  const val = e.target.value;
                  if (!dirty) {
                    setDraft(activeDraft);
                  }
                  setDomainText({ ...activeDomainText, [rule.id]: val });
                  setDirty(true);
                }}
                autoCorrect="off"
                autoCapitalize="none"
                spellCheck={false}
                className="dp-input h-8 mono text-[12px]"
                placeholder="gemini.google.com, openai.com, *.anthropic.com"
              />
            </div>
          ))}
        </div>
      </section>

      {/* Live query ring buffer */}
      <section className="space-y-2.5">
        <div className="flex items-center justify-between gap-2">
          <h2 className="text-[13px] font-semibold m-0 text-[var(--text-secondary)]">
            {t.splitDns.liveLogTitle}
          </h2>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => onToggleLogPause(!queryLog.paused)}
              className="dp-btn h-7 text-[11.5px]"
            >
              {queryLog.paused ? <Play size={11} /> : <Pause size={11} />}
              {queryLog.paused ? t.splitDns.resumeLog : t.splitDns.pauseLog}
            </button>
            <button type="button" onClick={onClearLog} className="dp-btn h-7 text-[11.5px]">
              {t.splitDns.clearLog}
            </button>
          </div>
        </div>

        <div className="dp-card overflow-hidden">
          {queryLog.events.length === 0 ? (
            <div style={{ color: "var(--text-muted)" }} className="p-6 text-center text-[12.5px]">
              {t.splitDns.emptyLog}
            </div>
          ) : (
            <div className="max-h-72 overflow-y-auto scroller divide-y divide-[var(--border-subtle)]">
              {queryLog.events.slice(0, 80).map((ev) => (
                <div
                  key={ev.seq}
                  className="px-3.5 py-2 flex items-center justify-between gap-3 text-[12px] mono hover:bg-[var(--surface-hover)]"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <span
                      className="dp-badge text-[10px]"
                      style={{
                        backgroundColor:
                          ev.action === "rule-routed"
                            ? "var(--accent-subtle)"
                            : ev.action === "suppressed-aaaa" || ev.action === "suppressed-quic"
                              ? "var(--warning-bg)"
                              : ev.action === "error"
                                ? "var(--error-bg)"
                                : "var(--surface-elevated)",
                        color:
                          ev.action === "rule-routed"
                            ? "var(--info)"
                            : ev.action === "suppressed-aaaa" || ev.action === "suppressed-quic"
                              ? "var(--warning)"
                              : ev.action === "error"
                                ? "var(--error)"
                                : "var(--text-secondary)",
                      }}
                    >
                      {ev.action}
                    </span>
                    <span className="truncate font-medium text-[var(--text-primary)]">
                      {ev.domain}
                    </span>
                    <span style={{ color: "var(--text-muted)" }} className="text-[10.5px]">
                      {QTYPE_LABELS[ev.qtype] ?? `TYPE${ev.qtype}`}
                    </span>
                  </div>
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="flex items-center gap-3 shrink-0 text-[11px]"
                  >
                    <span>{ev.upstreamId}</span>
                    <span>{ev.latencyMs.toFixed(1)} ms</span>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>
    </div>
  );
};
