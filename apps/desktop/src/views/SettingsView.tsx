import type React from "react";
import { useRef } from "react";
import { CheckCircle2, Download, ExternalLink, RefreshCw, RotateCw, Upload } from "lucide-react";
import type {
  AppSettings,
  Language,
  ReleaseUpdateInfo,
  StagedUpdateInfo,
  TargetMode,
  ThemeMode,
  UpdateProgressEvent,
  UserBundle,
} from "../types/ipc";
import type { Messages } from "../i18n/messages";
import type { UpdatePhase } from "../hooks/useUpdater";
import { Select } from "../components/Select";
import { Switch } from "../components/Switch";
import { ReleaseNotes } from "../components/ReleaseNotes";

function formatBytesMb(bytes?: number | null): string | null {
  if (!bytes || bytes <= 0) return null;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatReleaseDate(iso?: string | null): string | null {
  if (!iso) return null;
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return null;
  return date.toISOString().slice(0, 10);
}

interface SettingsViewProps {
  t: Messages;
  settings: AppSettings;
  theme: ThemeMode;
  systemScheme: "dark" | "light";
  onChangeTheme: (mode: ThemeMode) => void;
  onUpdateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  onSyncCatalog: () => Promise<void>;
  syncingCatalog: boolean;
  onExportBundle: () => Promise<void>;
  onImportBundle: (bundle: UserBundle) => Promise<void>;
  onImportError?: (message: string) => void;
  updateInfo: ReleaseUpdateInfo | null;
  checkingUpdate: boolean;
  updatePhase: UpdatePhase;
  updateProgress: UpdateProgressEvent | null;
  updateError: string | null;
  stagedUpdate: StagedUpdateInfo | null;
  onCheckUpdate: () => Promise<void>;
  onDownloadUpdate: () => Promise<void>;
  onInstallUpdate: () => Promise<void>;
  onOpenReleaseUrl: (url: string) => Promise<void>;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  t,
  settings,
  theme,
  systemScheme,
  onChangeTheme,
  onUpdateSettings,
  onSyncCatalog,
  syncingCatalog,
  onExportBundle,
  onImportBundle,
  onImportError,
  updateInfo,
  checkingUpdate,
  updatePhase,
  updateProgress,
  updateError,
  stagedUpdate,
  onCheckUpdate,
  onDownloadUpdate,
  onInstallUpdate,
  onOpenReleaseUrl,
}) => {
  const fileRef = useRef<HTMLInputElement | null>(null);
  const appVersion =
    updateInfo?.currentVersion ?? (typeof __APP_VERSION__ === "string" ? __APP_VERSION__ : "1.1.4");
  const progressPercent =
    updateProgress?.percent !== null && updateProgress?.percent !== undefined
      ? Math.max(0, Math.min(100, updateProgress.percent))
      : null;

  const handleFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const parsed = JSON.parse(text) as UserBundle;
      await onImportBundle(parsed);
    } catch (err) {
      onImportError?.(String(err));
    } finally {
      e.target.value = "";
    }
  };

  return (
    <div className="space-y-6 max-w-3xl">
      <div>
        <h1 className="text-[19px] font-semibold tracking-tight m-0">{t.settings.title}</h1>
        <p style={{ color: "var(--text-muted)" }} className="text-[12.5px] mt-1 mb-0">
          {t.settings.subtitle}
        </p>
      </div>

      {/* Appearance & Language */}
      <section className="dp-card p-5 space-y-4">
        <h2 className="text-[13.5px] font-semibold m-0">{t.settings.appearance}</h2>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <span className="block text-[12px] font-medium text-[var(--text-secondary)]">
              {t.settings.themeLabel}
            </span>
            <div className="grid grid-cols-3 gap-1.5">
              {(
                [
                  ["dark", t.settings.themeDark],
                  ["light", t.settings.themeLight],
                  [
                    "system",
                    `${t.settings.themeSystem} (${systemScheme === "dark" ? t.settings.themeShortDark : t.settings.themeShortLight})`,
                  ],
                ] as Array<[ThemeMode, string]>
              ).map(([mode, label]) => (
                <button
                  key={mode}
                  type="button"
                  onClick={() => {
                    onChangeTheme(mode);
                    void onUpdateSettings({ theme: mode });
                  }}
                  className={`dp-btn h-8 text-[12px] ${theme === mode ? "dp-btn-primary" : ""}`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <span className="block text-[12px] font-medium text-[var(--text-secondary)]">
              {t.settings.languageLabel}
            </span>
            <div className="grid grid-cols-2 gap-1.5">
              {(
                [
                  ["ru", "Русский"],
                  ["en", "English"],
                ] as Array<[Language, string]>
              ).map(([langCode, label]) => (
                <button
                  key={langCode}
                  type="button"
                  onClick={() => void onUpdateSettings({ language: langCode })}
                  className={`dp-btn h-8 text-[12px] ${settings.language === langCode ? "dp-btn-primary" : ""}`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
        </div>
      </section>

      {/* DNS Engine */}
      <section className="dp-card p-5 space-y-4">
        <h2 className="text-[13.5px] font-semibold m-0">{t.settings.dnsEngine}</h2>

        <div className="space-y-1.5">
          <span className="block text-[12px] font-medium text-[var(--text-secondary)]">
            {t.settings.targetModeLabel}
          </span>
          <Select
            ariaLabel={t.settings.targetModeLabel}
            value={settings.targetMode}
            options={[
              { value: "auto", label: t.settings.targetAuto },
              { value: "vpn", label: t.settings.targetVpn },
              { value: "physical", label: t.settings.targetPhysical },
              { value: "both", label: t.settings.targetBoth },
            ]}
            onChange={(nextMode) => void onUpdateSettings({ targetMode: nextMode as TargetMode })}
            className="max-w-xs"
          />
        </div>

        <div className="space-y-3 pt-1">
          {[
            {
              key: "encryptedOnlyDoh" as const,
              label: t.settings.encryptedOnlyLabel,
              desc: t.settings.encryptedOnlyDesc,
            },
            {
              key: "enableIpv6Doh" as const,
              label: t.settings.ipv6DohLabel,
              desc: t.settings.ipv6DohDesc,
            },
            {
              key: "bypassLanDomains" as const,
              label: t.settings.lanBypassLabel,
              desc: t.settings.lanBypassDesc,
            },
            {
              key: "closeToTray" as const,
              label: t.settings.closeToTrayLabel,
              desc: t.settings.closeToTrayDesc,
            },
          ].map((opt) => (
            <div
              key={opt.key}
              onClick={() => void onUpdateSettings({ [opt.key]: !settings[opt.key] })}
              className="flex items-start gap-3 cursor-pointer select-none"
            >
              <Switch
                checked={settings[opt.key]}
                onChange={(next) => void onUpdateSettings({ [opt.key]: next })}
                ariaLabel={opt.label}
                className="mt-0.5"
              />
              <div>
                <div className="text-[13px] font-medium">{opt.label}</div>
                {opt.desc && (
                  <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] mt-0.5">
                    {opt.desc}
                  </div>
                )}
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Catalog sync & JSON Import/Export */}
      <section className="dp-card p-5 space-y-3">
        <h2 className="text-[13.5px] font-semibold m-0">{t.settings.catalogSync}</h2>
        <div className="mono text-[11.5px] selectable" style={{ color: "var(--text-muted)" }}>
          {settings.catalogUrl}
        </div>
        <div className="flex flex-wrap items-center gap-2 pt-1">
          <button
            type="button"
            disabled={syncingCatalog}
            onClick={() => void onSyncCatalog()}
            className="dp-btn"
          >
            <RefreshCw size={13} className={syncingCatalog ? "animate-spin" : ""} />
            {t.settings.syncNow}
          </button>
          <button type="button" onClick={() => void onExportBundle()} className="dp-btn">
            <Download size={13} />
            {t.settings.exportConfig}
          </button>
          <button type="button" onClick={() => fileRef.current?.click()} className="dp-btn">
            <Upload size={13} />
            {t.settings.importConfig}
          </button>
          <input
            ref={fileRef}
            type="file"
            accept="application/json"
            onChange={handleFileChange}
            className="hidden"
          />
        </div>
      </section>

      {/* About & Updates */}
      <section className="dp-card p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-[13.5px] font-semibold m-0">{t.settings.aboutTitle}</h2>
          <div className="flex items-center gap-2.5">
            <span className="mono text-[11.5px]" style={{ color: "var(--text-muted)" }}>
              v{appVersion} · MIT License
            </span>
            <button
              type="button"
              disabled={checkingUpdate}
              onClick={() => void onCheckUpdate()}
              className="dp-btn h-7.5 px-2.5 text-[12px]"
            >
              <RefreshCw size={12} className={checkingUpdate ? "animate-spin" : ""} />
              {checkingUpdate ? t.settings.checkingUpdates : t.settings.checkUpdates}
            </button>
          </div>
        </div>
        {updateInfo && !updateInfo.hasUpdate && (
          <div
            className="px-3 py-2 flex items-center gap-2 text-[12px]"
            style={{
              backgroundColor: "var(--success-bg)",
              color: "var(--success)",
              borderRadius: "var(--control-radius)",
            }}
          >
            <CheckCircle2 size={14} className="shrink-0" />
            <span className="font-medium">
              {`${t.settings.upToDate} (v${updateInfo.currentVersion})`}
            </span>
          </div>
        )}
        {updateInfo?.hasUpdate && (
          <div
            className="p-3.5 space-y-3"
            style={{
              backgroundColor: "var(--surface-elevated)",
              border: "1px solid var(--border-strong)",
              borderRadius: "var(--control-radius)",
            }}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <span
                  className="dp-badge font-semibold"
                  style={{ backgroundColor: "var(--info-bg)", color: "var(--info)" }}
                >
                  {`${t.settings.updateAvailable}: v${updateInfo.latestVersion}`}
                </span>
                {formatReleaseDate(updateInfo.publishedAt) && (
                  <span className="mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                    {formatReleaseDate(updateInfo.publishedAt)}
                  </span>
                )}
                {formatBytesMb(updateInfo.assetSize) && (
                  <span className="mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                    {formatBytesMb(updateInfo.assetSize)}
                  </span>
                )}
              </div>
              <button
                type="button"
                onClick={() => void onOpenReleaseUrl(updateInfo.releaseUrl)}
                className="dp-btn h-7 px-2.5 text-[11.5px]"
              >
                <ExternalLink size={11} />
                {t.settings.viewOnGithub}
              </button>
            </div>

            {(updateInfo.releaseNotes || updateInfo.notesExcerpt) && (
              <div
                className="p-3 space-y-2"
                style={{
                  backgroundColor: "var(--surface-bg)",
                  border: "1px solid var(--border-subtle)",
                  borderRadius: "var(--control-radius)",
                }}
              >
                <div
                  className="text-[11px] font-semibold uppercase tracking-wider"
                  style={{ color: "var(--text-muted)" }}
                >
                  {t.settings.changelogTitle}
                </div>
                <ReleaseNotes markdown={updateInfo.releaseNotes ?? updateInfo.notesExcerpt} />
              </div>
            )}

            {(updatePhase === "downloading" ||
              updatePhase === "verifying" ||
              updatePhase === "extracting") && (
              <div className="space-y-2">
                <div className="flex items-center justify-between gap-2 text-[12px]">
                  <span className="font-medium" style={{ color: "var(--text-primary)" }}>
                    {updatePhase === "verifying"
                      ? t.settings.verifyingUpdate
                      : updatePhase === "extracting"
                        ? t.settings.extractingUpdate
                        : `${t.settings.downloadingUpdate} v${updateInfo.latestVersion}...`}
                  </span>
                  <span className="mono text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                    {[
                      formatBytesMb(updateProgress?.downloadedBytes) &&
                      formatBytesMb(updateProgress?.totalBytes ?? updateInfo.assetSize)
                        ? `${formatBytesMb(updateProgress?.downloadedBytes)} / ${formatBytesMb(updateProgress?.totalBytes ?? updateInfo.assetSize)}`
                        : null,
                      progressPercent !== null ? `${progressPercent}%` : null,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </div>
                <div
                  role="progressbar"
                  aria-label={t.settings.updateProgressLabel}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={progressPercent !== null ? progressPercent : undefined}
                  className="h-1.5 w-full overflow-hidden rounded-full"
                  style={{ backgroundColor: "var(--border-subtle)" }}
                >
                  {progressPercent !== null ? (
                    <div
                      className="h-full transition-[width] duration-150 ease-out rounded-full"
                      style={{
                        width: `${Math.max(4, progressPercent)}%`,
                        backgroundColor: "var(--accent)",
                      }}
                    />
                  ) : (
                    <div
                      data-indeterminate="true"
                      className="h-full rounded-full dp-progress-indeterminate"
                      style={{ backgroundColor: "var(--accent)" }}
                    />
                  )}
                </div>
              </div>
            )}

            {updatePhase === "error" && updateError && (
              <div
                className="px-2.5 py-2 text-[11.5px] selectable"
                style={{
                  backgroundColor: "var(--error-bg)",
                  color: "var(--error)",
                  borderRadius: "var(--control-radius)",
                }}
              >
                {updateError}
              </div>
            )}

            <div className="flex flex-wrap items-center justify-between gap-2.5">
              {updatePhase === "downloaded" ? (
                <>
                  <div
                    className="flex items-center gap-1.5 text-[12px] font-medium"
                    style={{ color: "var(--success)" }}
                  >
                    <CheckCircle2 size={14} className="shrink-0" />
                    <span>
                      {t.settings.updateReady}
                      {stagedUpdate ? ` · ${stagedUpdate.sha256.slice(0, 12)}` : ""}
                    </span>
                  </div>
                  <button
                    type="button"
                    onClick={() => void onInstallUpdate()}
                    className="dp-btn dp-btn-primary h-7.5 px-3 text-[12px]"
                  >
                    <RotateCw size={12} />
                    {t.settings.restartToUpdate}
                  </button>
                </>
              ) : updatePhase === "installing" ? (
                <div
                  className="flex items-center gap-2 text-[12px]"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <RefreshCw size={13} className="animate-spin" />
                  <span>{t.settings.installingUpdate}</span>
                </div>
              ) : updateInfo.assetUrl ? (
                <div className="flex flex-wrap items-center gap-2 ml-auto">
                  {updatePhase === "error" && (
                    <button
                      type="button"
                      onClick={() => void onOpenReleaseUrl(updateInfo.releaseUrl)}
                      className="dp-btn h-7.5 px-3 text-[12px]"
                    >
                      <ExternalLink size={12} />
                      {t.settings.openRelease}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={
                      updatePhase === "downloading" ||
                      updatePhase === "verifying" ||
                      updatePhase === "extracting"
                    }
                    onClick={() => void onDownloadUpdate()}
                    className="dp-btn dp-btn-primary h-7.5 px-3 text-[12px]"
                  >
                    <Download size={12} />
                    {updatePhase === "error" ? t.settings.retryUpdate : t.settings.downloadUpdate}
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  onClick={() => void onOpenReleaseUrl(updateInfo.releaseUrl)}
                  className="dp-btn dp-btn-primary h-7.5 px-3 text-[12px] ml-auto"
                >
                  <ExternalLink size={12} />
                  {t.settings.openRelease}
                </button>
              )}
            </div>
          </div>
        )}
        <p style={{ color: "var(--text-secondary)" }} className="text-[12.5px] m-0">
          {t.settings.aboutDesc}
        </p>
        <p style={{ color: "var(--text-muted)" }} className="text-[12px] m-0 pt-1">
          {t.settings.aboutAttribution}
        </p>
        <div className="flex flex-wrap items-center gap-4 pt-2 text-[12px]">
          <button
            type="button"
            onClick={() => void onOpenReleaseUrl("https://github.com/hiez1337/dnsplane")}
            style={{ color: "var(--info)" }}
            className="inline-flex items-center gap-1 bg-transparent border-0 p-0 cursor-pointer hover:underline text-[12px]"
          >
            github.com/hiez1337/dnsplane
            <ExternalLink size={11} />
          </button>
          <button
            type="button"
            onClick={() => void onOpenReleaseUrl("https://github.com/pingdotgg/t3code")}
            style={{ color: "var(--text-muted)" }}
            className="inline-flex items-center gap-1 bg-transparent border-0 p-0 cursor-pointer hover:underline text-[12px]"
          >
            {t.settings.uiInspirationLink}
            <ExternalLink size={11} />
          </button>
        </div>
      </section>
    </div>
  );
};
