import type { DeepDomainResult, DeepProbeReport, DomainVerdict } from "../../types/ipc";
import type { Messages } from "../../i18n/messages";

export const DEFAULT_E2E_DOMAINS = [
  "antigravity.google",
  "cloudcode-pa.googleapis.com",
  "gemini.google.com",
  "aistudio.google.com",
  "chatgpt.com",
  "api.openai.com",
  "claude.ai",
  "github.com",
];

export type StageState = "pass" | "warn" | "fail" | "skip";

export interface PipelineStages {
  dns: StageState;
  ip: StageState;
  tls: StageState;
  http: StageState;
}

export function getPipelineStages(verdict: DomainVerdict): PipelineStages {
  switch (verdict) {
    case "ok":
      return { dns: "pass", ip: "pass", tls: "pass", http: "pass" };
    case "geo-blocked403":
      return { dns: "pass", ip: "pass", tls: "pass", http: "warn" };
    case "sinkholed":
      return { dns: "pass", ip: "fail", tls: "skip", http: "skip" };
    case "cert-mismatch":
    case "tls-reset":
      return { dns: "pass", ip: "pass", tls: "fail", http: "skip" };
    case "timeout":
      return { dns: "pass", ip: "pass", tls: "warn", http: "skip" };
    case "dns-failed":
      return { dns: "fail", ip: "skip", tls: "skip", http: "skip" };
  }
}

export function stageStyle(state: StageState): { bg: string; fg: string } {
  switch (state) {
    case "pass":
      return { bg: "var(--success-bg)", fg: "var(--success)" };
    case "warn":
      return { bg: "var(--warning-bg)", fg: "var(--warning)" };
    case "fail":
      return { bg: "var(--error-bg)", fg: "var(--error)" };
    case "skip":
      return { bg: "var(--surface-elevated)", fg: "var(--text-muted)" };
  }
}

export function verdictStyle(v: string): { bg: string; fg: string } {
  if (v === "ok") return { bg: "var(--success-bg)", fg: "var(--success)" };
  if (v === "geo-blocked403" || v === "timeout") {
    return { bg: "var(--warning-bg)", fg: "var(--warning)" };
  }
  return { bg: "var(--error-bg)", fg: "var(--error)" };
}

export function formatVerdict(v: string): string {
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
}

export function parseCustomDomains(rawInput: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const raw of rawInput.split(/[,\s]+/)) {
    let cleaned = raw.trim();
    if (!cleaned) continue;
    if (cleaned.includes("://")) {
      try {
        cleaned = new URL(cleaned).hostname;
      } catch {
        // fall through to path stripping
      }
    } else {
      const hostPart = cleaned.split(/[/?#]/)[0] ?? "";
      cleaned = hostPart.split(":")[0] ?? "";
    }
    cleaned = cleaned.replace(/\.+$/, "").trim();
    if (!cleaned) continue;
    const key = cleaned.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      out.push(cleaned);
    }
  }
  return out;
}

export function getStageTooltips(
  d: DeepDomainResult,
  stages: PipelineStages,
  t: Messages,
): Record<keyof PipelineStages, string> {
  const diag = t.diagnostics;
  const dnsTip =
    stages.dns === "pass"
      ? `DNS: ${d.dnsMs !== null ? `${Math.round(d.dnsMs)} ms` : "OK"}${d.dohServerIp ? ` (${d.dohServerIp})` : ""}`
      : `DNS: ${d.detail || diag.stageFailed}`;
  const ipTip =
    stages.ip === "pass"
      ? `IP: ${d.resolvedIpv4.join(", ") || "OK"}`
      : stages.ip === "fail"
        ? `IP: ${diag.stageSinkhole} (${d.resolvedIpv4.join(", ") || diag.stageBlocked})`
        : `IP: ${diag.stageSkipped}`;
  const tlsTip =
    stages.tls === "pass"
      ? `TLS + SNI (${d.domain}): ${d.tlsHttpsMs !== null ? `${Math.round(d.tlsHttpsMs)} ms` : diag.stageValid}${d.connectedIp ? ` ${diag.stageVia} ${d.connectedIp}:443` : ""}`
      : stages.tls === "skip"
        ? `TLS: ${diag.stageSkipped}`
        : `TLS${d.connectedIp ? ` (${d.connectedIp}:443)` : ""}: ${d.detail || d.verdict}`;
  const httpTip =
    stages.http === "pass"
      ? `HTTPS HEAD /: HTTP ${d.httpStatus ?? "OK"}`
      : stages.http === "warn"
        ? `HTTPS HEAD /: HTTP ${d.httpStatus ?? 403} (${diag.stageGeoBlocked})`
        : `HTTPS: ${diag.stageSkipped}`;
  return { dns: dnsTip, ip: ipTip, tls: tlsTip, http: httpTip };
}

export interface ReportStats {
  ok: number;
  warn: number;
  fail: number;
  geoBlocked: number;
  timeouts: number;
  count: number;
  total: number;
  stagePass: {
    dns: number;
    ip: number;
    tls: number;
    http: number;
  };
}

export function computeReportStats(deepReport: DeepProbeReport): ReportStats {
  let ok = 0;
  let warn = 0;
  let fail = 0;
  let geoBlocked = 0;
  let timeouts = 0;
  const stagePass = { dns: 0, ip: 0, tls: 0, http: 0 };

  for (const d of deepReport.domains) {
    const stages = getPipelineStages(d.verdict);
    if (stages.dns === "pass") stagePass.dns += 1;
    if (stages.ip === "pass") stagePass.ip += 1;
    if (stages.tls === "pass") stagePass.tls += 1;
    if (stages.http === "pass") stagePass.http += 1;

    if (d.verdict === "ok") {
      ok += 1;
    } else if (d.verdict === "geo-blocked403") {
      warn += 1;
      geoBlocked += 1;
    } else if (d.verdict === "timeout") {
      warn += 1;
      timeouts += 1;
    } else {
      fail += 1;
    }
  }

  const count = deepReport.domains.length;
  const total = Math.max(count, 1);
  return { ok, warn, fail, geoBlocked, timeouts, count, total, stagePass };
}
