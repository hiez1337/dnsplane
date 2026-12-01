import React, { useRef } from "react";
import { Download, ExternalLink, RefreshCw, Upload } from "lucide-react";
import type {
  AppSettings,
  Language,
  TargetMode,
  ThemeMode,
  UserBundle,
} from "../types/ipc";
import type { Messages } from "../i18n/messages";
import { Select } from "../components/Select";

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
}) => {
  const fileRef = useRef<HTMLInputElement | null>(null);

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
            <label className="block text-[12px] font-medium text-[var(--text-secondary)]">
              {t.settings.themeLabel}
            </label>
            <div className="grid grid-cols-3 gap-1.5">
              {(
                [
                  ["dark", t.settings.themeDark],
                  ["light", t.settings.themeLight],
                  [
                    "system",
                    `${t.settings.themeSystem} (${systemScheme === "dark" ? "D" : "L"})`,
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
            <label className="block text-[12px] font-medium text-[var(--text-secondary)]">
              {t.settings.languageLabel}
            </label>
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
          <label className="block text-[12px] font-medium text-[var(--text-secondary)]">
            {t.settings.targetModeLabel}
          </label>
          <Select
            ariaLabel={t.settings.targetModeLabel}
            value={settings.targetMode}
            options={[
              { value: "auto", label: t.settings.targetAuto },
              { value: "vpn", label: t.settings.targetVpn },
              { value: "physical", label: t.settings.targetPhysical },
              { value: "both", label: t.settings.targetBoth },
            ]}
            onChange={(nextMode) =>
              void onUpdateSettings({ targetMode: nextMode as TargetMode })
            }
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
              desc: null,
            },
          ].map((opt) => (
            <label key={opt.key} className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={settings[opt.key]}
                onChange={(e) => void onUpdateSettings({ [opt.key]: e.target.checked })}
                className="mt-0.5 w-4 h-4 accent-[var(--accent)] cursor-pointer"
              />
              <div>
                <div className="text-[13px] font-medium">{opt.label}</div>
                {opt.desc && (
                  <div style={{ color: "var(--text-muted)" }} className="text-[11.5px] mt-0.5">
                    {opt.desc}
                  </div>
                )}
              </div>
            </label>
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

      {/* About & Attribution */}
      <section className="dp-card p-5 space-y-2">
        <div className="flex items-center justify-between">
          <h2 className="text-[13.5px] font-semibold m-0">{t.settings.aboutTitle}</h2>
          <span className="mono text-[11.5px]" style={{ color: "var(--text-muted)" }}>
            v1.0.4 · MIT License
          </span>
        </div>
        <p style={{ color: "var(--text-secondary)" }} className="text-[12.5px] m-0">
          {t.settings.aboutDesc}
        </p>
        <p style={{ color: "var(--text-muted)" }} className="text-[12px] m-0 pt-1">
          {t.settings.aboutAttribution}
        </p>
        <div className="flex items-center gap-4 pt-2 text-[12px]">
          <a
            href="https://github.com/hiez1337/dnsplane"
            target="_blank"
            rel="noreferrer"
            style={{ color: "var(--info)" }}
            className="inline-flex items-center gap-1 no-underline hover:underline"
          >
            github.com/hiez1337/dnsplane
            <ExternalLink size={11} />
          </a>
          <a
            href="https://github.com/pingdotgg/t3code"
            target="_blank"
            rel="noreferrer"
            style={{ color: "var(--text-muted)" }}
            className="inline-flex items-center gap-1 no-underline hover:underline"
          >
            UI Inspiration: T3 Code
            <ExternalLink size={11} />
          </a>
        </div>
      </section>
    </div>
  );
};
