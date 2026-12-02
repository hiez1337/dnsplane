import type React from "react";
import { useId, useMemo, useState } from "react";
import { Activity, AlertTriangle, Eye, Play, Plus, Search, Sparkles, Trash2 } from "lucide-react";
import type {
  AvailabilityEntry,
  AvailabilityMatrix,
  Language,
  ResolverCategory,
  ResolverProfile,
} from "../types/ipc";
import type { Messages } from "../i18n/messages";
import { ProviderIcon } from "../components/ProviderIcon";

interface ResolversViewProps {
  t: Messages;
  lang: Language;
  resolvers: ResolverProfile[];
  activeResolverId: string | null;
  matrix: AvailabilityMatrix | null;
  probing: boolean;
  busyId: string | null;
  onProbeAll: () => void;
  onApply: (id: string, dryRun?: boolean) => void;
  onDeepProbe: (id: string) => void;
  onOpenAddPersonal: () => void;
  onDeleteCustom: (id: string) => void;
}

const CATEGORIES: Array<ResolverCategory | "all"> = [
  "all",
  "ai-access",
  "speed",
  "privacy",
  "adblock",
  "family",
  "domestic",
  "custom",
];

export const ResolversView: React.FC<ResolversViewProps> = ({
  t,
  lang,
  resolvers,
  activeResolverId,
  matrix,
  probing,
  busyId,
  onProbeAll,
  onApply,
  onDeepProbe,
  onOpenAddPersonal,
  onDeleteCustom,
}) => {
  const [category, setCategory] = useState<ResolverCategory | "all">("all");
  const [search, setSearch] = useState("");
  const [expandedIps, setExpandedIps] = useState<Record<string, boolean>>({});
  const tableTitleId = useId();
  const isAnyBusy = busyId !== null;

  const latencyMap = useMemo(() => {
    const map = new Map<string, AvailabilityEntry>();
    if (matrix) {
      for (const entry of matrix.results) {
        map.set(entry.resolverId, entry);
      }
    }
    return map;
  }, [matrix]);

  const recommendedSet = useMemo(() => new Set(matrix?.recommendedIds ?? []), [matrix]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return resolvers.filter((r) => {
      if (category !== "all" && r.category !== category) return false;
      if (!q) return true;
      return (
        r.name.toLowerCase().includes(q) ||
        r.provider.toLowerCase().includes(q) ||
        r.id.toLowerCase().includes(q) ||
        r.dohUrl.toLowerCase().includes(q) ||
        r.tags.some((tag) => tag.toLowerCase().includes(q)) ||
        r.summaryEn.toLowerCase().includes(q) ||
        r.summaryRu.toLowerCase().includes(q)
      );
    });
  }, [resolvers, category, search]);

  const showSniWarning =
    category === "ai-access" || filtered.some((r) => r.trustTier === "third-party-sni-proxy");

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 id={tableTitleId} className="text-[19px] font-semibold tracking-tight m-0">
            {t.resolvers.title}
          </h1>
          <p style={{ color: "var(--text-muted)" }} className="text-[12.5px] mt-1 mb-0">
            {t.resolvers.subtitle}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button type="button" onClick={onOpenAddPersonal} className="dp-btn">
            <Plus size={14} />
            {t.resolvers.addPersonal}
          </button>
          <button
            type="button"
            disabled={probing}
            onClick={onProbeAll}
            className="dp-btn dp-btn-primary"
          >
            <Activity size={14} className={probing ? "animate-pulse" : ""} />
            {probing ? t.resolvers.testing : t.resolvers.testAll}
          </button>
        </div>
      </div>

      {/* Filter bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-1.5">
          {CATEGORIES.map((cat) => {
            const active = category === cat;
            const count =
              cat === "all" ? resolvers.length : resolvers.filter((r) => r.category === cat).length;
            if (cat === "custom" && count === 0) return null;
            return (
              <button
                key={cat}
                type="button"
                onClick={() => setCategory(cat)}
                style={{
                  backgroundColor: active ? "var(--text-primary)" : "var(--surface-bg)",
                  color: active ? "var(--canvas-bg)" : "var(--text-secondary)",
                  border: `1px solid ${active ? "var(--text-primary)" : "var(--border-subtle)"}`,
                  borderRadius: "var(--control-radius)",
                }}
                className="h-7.5 px-2.5 text-[12px] font-medium cursor-pointer transition-colors inline-flex items-center gap-1.5"
              >
                <span>{cat === "all" ? t.resolvers.allCategories : t.categories[cat]}</span>
                <span className="mono text-[10.5px] opacity-70">{count}</span>
              </button>
            );
          })}
        </div>

        <div className="relative w-72 max-w-full">
          <Search
            size={14}
            style={{ color: "var(--text-muted)" }}
            className="absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none"
          />
          <input
            aria-label={t.resolvers.searchPlaceholder}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t.resolvers.searchPlaceholder}
            className="dp-input pl-8 h-8.5 text-[12.5px]"
          />
        </div>
      </div>

      {/* Transparent SNI-proxy disclosure */}
      {showSniWarning && (
        <div
          style={{
            backgroundColor: "var(--warning-bg)",
            border: "1px solid color-mix(in srgb, var(--warning) 35%, transparent)",
            borderRadius: "var(--control-radius)",
          }}
          className="px-4 py-3 flex items-start gap-2.5 text-[12px]"
        >
          <AlertTriangle
            size={15}
            style={{ color: "var(--warning)" }}
            className="shrink-0 mt-0.5"
          />
          <div>
            <div style={{ color: "var(--warning)" }} className="font-semibold">
              {t.resolvers.sniDisclosureTitle}
            </div>
            <div style={{ color: "var(--text-secondary)" }} className="mt-0.5">
              {t.resolvers.sniDisclosureBody}
            </div>
          </div>
        </div>
      )}

      {/* Resolver catalog table */}
      <div
        tabIndex={0}
        role="region"
        aria-labelledby={tableTitleId}
        className="dp-table-wrapper scroller"
      >
        <table className="dp-table">
          <thead>
            <tr>
              <th>{t.resolvers.colResolver}</th>
              <th>{t.resolvers.colProtocol}</th>
              <th>{t.resolvers.colLatency}</th>
              <th>{t.resolvers.colTrust}</th>
              <th className="text-right">{t.resolvers.colActions}</th>
            </tr>
          </thead>
          <tbody>
            {filtered.map((r) => {
              const probe = latencyMap.get(r.id);
              const isActive = activeResolverId === r.id;
              const isRecommended = recommendedSet.has(r.id);
              return (
                <tr key={r.id}>
                  <th>
                    <div className="flex items-start gap-2.5">
                      <ProviderIcon iconId={r.iconId} size={22} className="mt-0.5 shrink-0" />
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5 flex-wrap">
                          <span className="text-[13px] font-semibold">{r.name}</span>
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
                          {isRecommended && (
                            <span
                              className="dp-badge"
                              style={{
                                backgroundColor: "var(--accent-subtle)",
                                color: "var(--info)",
                              }}
                            >
                              <Sparkles size={10} />
                              {t.resolvers.recommendedTag}
                            </span>
                          )}
                        </div>
                        <div
                          style={{ color: "var(--text-muted)" }}
                          className="text-[11.5px] font-normal mt-0.5 max-w-md"
                        >
                          {lang === "ru" ? r.summaryRu : r.summaryEn}
                        </div>
                      </div>
                    </div>
                  </th>

                  <td data-label={t.resolvers.colProtocol}>
                    <div className="mono text-[11.5px] selectable">
                      {(expandedIps[r.id] ? r.ipv4 : r.ipv4.slice(0, 2)).join(", ")}
                      {r.ipv4.length > 2 && (
                        <button
                          type="button"
                          onClick={() =>
                            setExpandedIps((prev) => ({ ...prev, [r.id]: !prev[r.id] }))
                          }
                          title={r.ipv4.join(", ")}
                          style={{
                            backgroundColor: "var(--surface-elevated)",
                            color: "var(--info)",
                            border: "1px solid var(--border-subtle)",
                          }}
                          className="ml-1.5 px-1.5 py-0.5 rounded text-[10px] cursor-pointer align-middle"
                        >
                          {expandedIps[r.id] ? "−" : `+${r.ipv4.length - 2} IP`}
                        </button>
                      )}
                    </div>
                    <div className="flex items-center gap-1 mt-1 flex-wrap">
                      <span
                        className="dp-badge mono text-[10px]"
                        style={{
                          backgroundColor: "var(--surface-elevated)",
                          color: "var(--text-secondary)",
                        }}
                      >
                        DoH{r.requiresHttp2 ? " H2" : ""}
                      </span>
                      {r.ipv6.length > 0 && (
                        <span
                          className="dp-badge mono text-[10px]"
                          title={r.ipv6.join(", ")}
                          style={{
                            backgroundColor: "var(--surface-elevated)",
                            color: "var(--text-secondary)",
                          }}
                        >
                          IPv6{r.ipv6.length > 2 ? ` (${r.ipv6.length})` : ""}
                        </span>
                      )}
                      {r.dynamicBootstrap && (
                        <span
                          className="dp-badge text-[10px]"
                          style={{
                            backgroundColor: "var(--info-bg)",
                            color: "var(--info)",
                          }}
                        >
                          {t.resolvers.dynamicBootstrap}
                        </span>
                      )}
                    </div>
                  </td>

                  <td data-label={t.resolvers.colLatency}>
                    {probe ? (
                      <span
                        className="dp-badge mono"
                        style={{
                          backgroundColor:
                            probe.status === "online"
                              ? "var(--success-bg)"
                              : probe.status === "degraded"
                                ? "var(--warning-bg)"
                                : "var(--error-bg)",
                          color:
                            probe.status === "online"
                              ? "var(--success)"
                              : probe.status === "degraded"
                                ? "var(--warning)"
                                : "var(--error)",
                        }}
                      >
                        {probe.latencyMs !== null
                          ? `${Math.round(probe.latencyMs)} ms`
                          : probe.status}
                      </span>
                    ) : (
                      <span style={{ color: "var(--text-muted)" }} className="mono text-[11.5px]">
                        —
                      </span>
                    )}
                  </td>

                  <td data-label={t.resolvers.colTrust}>
                    <span
                      className="dp-badge"
                      style={{
                        backgroundColor:
                          r.trustTier === "third-party-sni-proxy"
                            ? "var(--warning-bg)"
                            : r.trustTier === "clean-public"
                              ? "var(--success-bg)"
                              : "var(--surface-elevated)",
                        color:
                          r.trustTier === "third-party-sni-proxy"
                            ? "var(--warning)"
                            : r.trustTier === "clean-public"
                              ? "var(--success)"
                              : "var(--text-secondary)",
                      }}
                    >
                      {t.trust[r.trustTier]}
                    </span>
                  </td>

                  <td data-label={t.resolvers.colActions}>
                    <div className="flex items-center justify-end gap-1.5">
                      <button
                        type="button"
                        disabled={isAnyBusy}
                        onClick={() => onApply(r.id, false)}
                        className={`dp-btn h-7.5 px-2.5 text-[12px] ${isActive ? "" : "dp-btn-primary"}`}
                      >
                        <Play size={11} />
                        {t.resolvers.apply}
                      </button>
                      <button
                        type="button"
                        disabled={isAnyBusy}
                        onClick={() => onApply(r.id, true)}
                        className="dp-btn h-7.5 px-2 text-[11.5px]"
                        aria-label={`${t.resolvers.dryRun}: ${r.name}`}
                        title={t.resolvers.dryRun}
                      >
                        <Eye size={12} />
                      </button>
                      <button
                        type="button"
                        onClick={() => onDeepProbe(r.id)}
                        className="dp-btn h-7.5 px-2 text-[11.5px]"
                        aria-label={`${t.resolvers.deepProbe}: ${r.name}`}
                        title={t.resolvers.deepProbe}
                      >
                        <Activity size={12} />
                      </button>
                      {!r.builtin && (
                        <button
                          type="button"
                          disabled={isAnyBusy}
                          onClick={() => onDeleteCustom(r.id)}
                          className="dp-btn dp-btn-danger h-7.5 px-2"
                          aria-label={`${t.resolvers.deleteCustom}: ${r.name}`}
                          title={t.resolvers.deleteCustom}
                        >
                          <Trash2 size={12} />
                        </button>
                      )}
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};
