import type React from "react";
import { AlertCircle, AlertTriangle, CheckCircle2, Wifi } from "lucide-react";
import type { CaptivePortalStatus } from "../../types/ipc";
import type { Messages } from "../../i18n/messages";

interface CaptivePortalCardProps {
  t: Messages;
  captive: CaptivePortalStatus | null;
  checkingCaptive: boolean;
  onRunCaptiveCheck: () => void;
}

export const CaptivePortalCard: React.FC<CaptivePortalCardProps> = ({
  t,
  captive,
  checkingCaptive,
  onRunCaptiveCheck,
}) => {
  return (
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
            {captive.detected ? (
              <AlertTriangle size={14} data-testid="captive-icon-detected" />
            ) : captive.online ? (
              <CheckCircle2 size={14} data-testid="captive-icon-online" />
            ) : (
              <AlertCircle size={14} data-testid="captive-icon-offline" />
            )}
            <span>
              {captive.detected
                ? t.diagnostics.captiveDetected
                : captive.online
                  ? t.diagnostics.captiveDirect
                  : t.diagnostics.captiveOffline}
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
  );
};
