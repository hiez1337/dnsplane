import type React from "react";
import { useId } from "react";
import { RotateCcw, ShieldAlert, ShieldCheck, Trash2 } from "lucide-react";
import type { BackupSnapshot, NrptAuditReport } from "../types/ipc";
import type { Messages } from "../i18n/messages";

function formatBackupDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso || "—";
  return date.toLocaleString();
}

interface NrptBackupsViewProps {
  t: Messages;
  nrpt: NrptAuditReport;
  backups: BackupSnapshot[];
  busy: boolean;
  onCleanNrpt: () => void;
  onRestoreBackup: (id: string, restoreNrpt: boolean) => void;
}

export const NrptBackupsView: React.FC<NrptBackupsViewProps> = ({
  t,
  nrpt,
  backups,
  busy,
  onCleanNrpt,
  onRestoreBackup,
}) => {
  const nrptTableId = useId();

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-[19px] font-semibold tracking-tight m-0">{t.nrptBackups.title}</h1>
        <p style={{ color: "var(--text-muted)" }} className="text-[12.5px] mt-1 mb-0">
          {t.nrptBackups.subtitle}
        </p>
      </div>

      {/* NRPT Section */}
      <section className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <h2
              id={nrptTableId}
              className="text-[13px] font-semibold m-0 text-[var(--text-secondary)]"
            >
              {t.nrptBackups.nrptTitle}
            </h2>
            <span
              className="dp-badge mono"
              style={{
                backgroundColor: nrpt.flaggedCount > 0 ? "var(--warning-bg)" : "var(--success-bg)",
                color: nrpt.flaggedCount > 0 ? "var(--warning)" : "var(--success)",
              }}
            >
              {nrpt.flaggedCount > 0
                ? `${nrpt.flaggedCount} ${t.nrptBackups.flaggedCountSuffix}`
                : `${nrpt.totalRules} ${t.nrptBackups.cleanCountSuffix}`}
            </span>
          </div>

          {nrpt.flaggedCount > 0 && (
            <button
              type="button"
              disabled={busy}
              onClick={onCleanNrpt}
              className="dp-btn dp-btn-danger h-8 text-[12px]"
            >
              <Trash2 size={13} />
              {t.nrptBackups.cleanFlagged}
            </button>
          )}
        </div>

        {nrpt.rules.length === 0 ? (
          <div className="dp-card p-5 flex items-center gap-2.5 text-[12.5px]">
            <ShieldCheck size={16} style={{ color: "var(--success)" }} />
            <span style={{ color: "var(--text-secondary)" }}>{t.nrptBackups.noNrpt}</span>
          </div>
        ) : (
          <div
            tabIndex={0}
            role="region"
            aria-labelledby={nrptTableId}
            className="dp-table-wrapper scroller"
          >
            <table className="dp-table">
              <thead>
                <tr>
                  <th>{t.nrptBackups.colRule}</th>
                  <th>{t.nrptBackups.colNamespace}</th>
                  <th>{t.nrptBackups.colServers}</th>
                  <th>{t.nrptBackups.colAudit}</th>
                </tr>
              </thead>
              <tbody>
                {nrpt.rules.map((rule) => (
                  <tr key={rule.name}>
                    <th className="mono text-[12px]">{rule.name}</th>
                    <td data-label={t.nrptBackups.colNamespace} className="mono text-[12px]">
                      {rule.namespace.join(", ") || "—"}
                    </td>
                    <td data-label={t.nrptBackups.colServers} className="mono text-[12px]">
                      {rule.genericDnsServers.join(", ") || "—"}
                    </td>
                    <td data-label={t.nrptBackups.colAudit}>
                      {rule.isFlagged ? (
                        <span
                          className="dp-badge"
                          style={{
                            backgroundColor: "var(--warning-bg)",
                            color: "var(--warning)",
                          }}
                        >
                          <ShieldAlert size={11} />
                          {rule.flagReasons.join("; ")}
                        </span>
                      ) : (
                        <span
                          className="dp-badge"
                          style={{
                            backgroundColor: "var(--success-bg)",
                            color: "var(--success)",
                          }}
                        >
                          OK
                        </span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {/* Backups Section */}
      <section className="space-y-3">
        <h2 className="text-[13px] font-semibold m-0 text-[var(--text-secondary)]">
          {t.nrptBackups.backupsTitle}
        </h2>

        {backups.length === 0 ? (
          <div className="dp-card p-5 text-[12.5px]" style={{ color: "var(--text-muted)" }}>
            {t.nrptBackups.noBackups}
          </div>
        ) : (
          <div className="space-y-2">
            {backups.map((b) => (
              <div
                key={b.id}
                className="dp-card px-4 py-3 flex flex-wrap items-center justify-between gap-3"
              >
                <div className="space-y-0.5 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-semibold text-[13px]">{b.label}</span>
                    <span className="mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                      {formatBackupDate(b.createdAt)}
                    </span>
                  </div>
                  <div className="mono text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                    {b.adapters.length} {t.nrptBackups.adaptersUnit} · {b.nrptRules.length}{" "}
                    {t.nrptBackups.nrptRulesUnit} · ID: {b.id}
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => onRestoreBackup(b.id, false)}
                    className="dp-btn h-7.5 text-[12px]"
                  >
                    <RotateCcw size={12} />
                    {t.nrptBackups.restoreDns}
                  </button>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => onRestoreBackup(b.id, true)}
                    className="dp-btn h-7.5 text-[12px]"
                  >
                    {t.nrptBackups.restoreWithNrpt}
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
};
