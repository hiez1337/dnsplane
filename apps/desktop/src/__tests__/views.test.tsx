import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { App } from "../App";
import { api } from "../lib/tauriApi";
import { MESSAGES } from "../i18n/messages";
import { SettingsView } from "../views/SettingsView";
import { NrptBackupsView } from "../views/NrptBackupsView";
import { CaptivePortalCard } from "../views/diagnostics/CaptivePortalCard";
import type { AppSettings, ReleaseUpdateInfo } from "../types/ipc";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const BASE_SETTINGS: AppSettings = {
  mode: "os-native-doh",
  theme: "dark",
  language: "en",
  targetMode: "auto",
  activeResolverId: "cloudflare",
  defaultSplitUpstreamId: "cloudflare",
  fallbackSplitUpstreamIds: [],
  encryptedOnlyDoh: true,
  enableIpv6Doh: true,
  bypassLanDomains: true,
  closeToTray: false,
  autoWatchNetwork: true,
  catalogUrl: "https://example.com/catalog.json",
  favoriteResolverIds: [],
};

const UPDATE_INFO: ReleaseUpdateInfo = {
  currentVersion: "1.1.4",
  latestVersion: "1.2.0",
  hasUpdate: true,
  releaseUrl: "https://github.com/hiez1337/dnsplane/releases/tag/v1.2.0",
  assetUrl: "https://github.com/hiez1337/dnsplane/releases/download/v1.2.0/dnsplane.zip",
  assetSize: 6_000_000,
};

describe("Targeted view & error-handling regressions", () => {
  it("shows error toast when restoreBackup returns success: false", async () => {
    vi.spyOn(api, "restoreBackup").mockResolvedValueOnce({
      success: false,
      dryRun: false,
      backupId: "20261201-114500-pre-apply",
      nrptCleaned: 0,
      actions: [],
      warnings: [],
      error: "Access denied restoring adapter DNS",
    });

    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "NRPT и бэкапы" }));
    const main = screen.getByRole("main");
    fireEvent.click(within(main).getByRole("button", { name: "Восстановить DNS" }));

    await waitFor(() => {
      const alert = screen.getByRole("alert");
      expect(alert.textContent).toContain("Access denied restoring adapter DNS");
    });
  });

  it("guards invalid backup timestamp instead of rendering Invalid Date", () => {
    render(
      <NrptBackupsView
        t={MESSAGES.en}
        nrpt={{ totalRules: 0, flaggedCount: 0, cleanCount: 0, rules: [] }}
        backups={[
          {
            id: "bad-ts",
            label: "pre-apply",
            createdAt: "not-a-valid-date",
            adapters: [],
            nrptRules: [],
          },
        ]}
        busy={false}
        onCleanNrpt={vi.fn()}
        onRestoreBackup={vi.fn()}
      />,
    );

    expect(screen.queryByText("Invalid Date")).toBeNull();
    expect(screen.getByText("not-a-valid-date")).toBeTruthy();
  });

  it("renders indeterminate progress bar properly when percent is null and routes external links through onOpenReleaseUrl", () => {
    const onOpenReleaseUrl = vi.fn().mockResolvedValue(undefined);

    render(
      <SettingsView
        t={MESSAGES.en}
        settings={BASE_SETTINGS}
        theme="dark"
        systemScheme="dark"
        onChangeTheme={vi.fn()}
        onUpdateSettings={vi.fn().mockResolvedValue(undefined)}
        onSyncCatalog={vi.fn().mockResolvedValue(undefined)}
        syncingCatalog={false}
        onExportBundle={vi.fn().mockResolvedValue(undefined)}
        onImportBundle={vi.fn().mockResolvedValue(undefined)}
        updateInfo={UPDATE_INFO}
        checkingUpdate={false}
        updatePhase="verifying"
        updateProgress={{
          status: "verifying",
          version: "1.2.0",
          downloadedBytes: 6_000_000,
          totalBytes: 6_000_000,
          percent: null,
        }}
        updateError={null}
        stagedUpdate={null}
        onCheckUpdate={vi.fn().mockResolvedValue(undefined)}
        onDownloadUpdate={vi.fn().mockResolvedValue(undefined)}
        onInstallUpdate={vi.fn().mockResolvedValue(undefined)}
        onOpenReleaseUrl={onOpenReleaseUrl}
      />,
    );

    const progressbar = screen.getByRole("progressbar");
    expect(progressbar.getAttribute("aria-valuenow")).toBeNull();
    expect(progressbar.querySelector('[data-indeterminate="true"]')).not.toBeNull();

    // External project links route via onOpenReleaseUrl instead of raw <a target="_blank">
    fireEvent.click(screen.getByRole("button", { name: /github\.com\/hiez1337\/dnsplane/i }));
    expect(onOpenReleaseUrl).toHaveBeenCalledWith("https://github.com/hiez1337/dnsplane");

    fireEvent.click(screen.getByRole("button", { name: /UI Inspiration: T3 Code/i }));
    expect(onOpenReleaseUrl).toHaveBeenCalledWith("https://github.com/pingdotgg/t3code");
  });

  it("renders AlertCircle icon for offline captive portal state instead of CheckCircle2", () => {
    render(
      <CaptivePortalCard
        t={MESSAGES.en}
        captive={{
          detected: false,
          online: false,
          redirectUrl: null,
          detail: "NCSI request failed",
        }}
        checkingCaptive={false}
        onRunCaptiveCheck={vi.fn()}
      />,
    );

    expect(screen.getByText("Offline / Blocked")).toBeTruthy();
    expect(screen.getByTestId("captive-icon-offline")).toBeTruthy();
    expect(screen.queryByTestId("captive-icon-online")).toBeNull();
  });

  it("renders startup error fallback card with Retry button when initial load fails", async () => {
    const spy = vi.spyOn(api, "getFullStatus").mockRejectedValueOnce("IPC bridge failed");

    render(<App />);

    const retryBtn = await screen.findByRole("button", { name: "Повторить" });
    expect(screen.getByText("Не удалось загрузить сетевой статус DNSPlane")).toBeTruthy();

    spy.mockRestore();
    fireEvent.click(retryBtn);

    await waitFor(() => {
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
    });
  });

  it("shows error toast when captive pause returns success: false", async () => {
    vi.spyOn(api, "pauseForCaptivePortal").mockResolvedValueOnce({
      success: false,
      dryRun: false,
      backupId: null,
      nrptCleaned: 0,
      actions: [],
      warnings: [],
      error: "Captive pause requires elevation",
    });

    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Пауза 5м (Wi-Fi)" }));

    await waitFor(() => {
      expect(screen.getByRole("alert").textContent).toContain("Captive pause requires elevation");
    });
  });
});
