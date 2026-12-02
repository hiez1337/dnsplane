import type React from "react";
import { useMemo } from "react";
import type {
  BrowserDnsFinding,
  BrowserPolicyMode,
  CaptivePortalStatus,
  DeepProbeReport,
  Language,
  ResolverProfile,
} from "../types/ipc";
import type { Messages } from "../i18n/messages";
import { E2eProbeSection } from "./diagnostics/E2eProbeSection";
import { BrowserAuditCard } from "./diagnostics/BrowserAuditCard";
import { CaptivePortalCard } from "./diagnostics/CaptivePortalCard";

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
  browserPolicyBusyId: string | null;
  onSetBrowserPolicy: (browserId: string, mode: BrowserPolicyMode, resolverId?: string) => void;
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
  browserPolicyBusyId,
  onSetBrowserPolicy,
  captive,
  checkingCaptive,
  onRunCaptiveCheck,
}) => {
  const resolverOptions = useMemo(
    () => resolvers.map((r) => ({ value: r.id, label: r.name })),
    [resolvers],
  );

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-[19px] font-semibold tracking-tight m-0">{t.diagnostics.title}</h1>
        <p style={{ color: "var(--text-muted)" }} className="text-[12.5px] mt-1 mb-0">
          {t.diagnostics.subtitle}
        </p>
      </div>

      <E2eProbeSection
        t={t}
        resolvers={resolvers}
        resolverOptions={resolverOptions}
        selectedResolverId={selectedResolverId}
        onSelectResolverId={onSelectResolverId}
        deepReport={deepReport}
        probingDeep={probingDeep}
        onRunDeepProbe={onRunDeepProbe}
      />

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-4">
        <BrowserAuditCard
          t={t}
          lang={lang}
          resolvers={resolvers}
          resolverOptions={resolverOptions}
          selectedResolverId={selectedResolverId}
          browsers={browsers}
          auditingBrowsers={auditingBrowsers}
          onRunBrowserAudit={onRunBrowserAudit}
          browserPolicyBusyId={browserPolicyBusyId}
          onSetBrowserPolicy={onSetBrowserPolicy}
        />

        <CaptivePortalCard
          t={t}
          captive={captive}
          checkingCaptive={checkingCaptive}
          onRunCaptiveCheck={onRunCaptiveCheck}
        />
      </div>
    </div>
  );
};
