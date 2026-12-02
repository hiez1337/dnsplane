import { invoke } from "@tauri-apps/api/core";
import type {
  AddPersonalResolverInput,
  ApplyOutcome,
  AppSettings,
  AvailabilityMatrix,
  BackupSnapshot,
  BrowserDnsFinding,
  BrowserPolicyMode,
  CaptivePortalStatus,
  DeepProbeReport,
  FullStatusPayload,
  ProbeGoal,
  ProxyStats,
  QueryLogPayload,
  ReleaseUpdateInfo,
  ResolverCatalog,
  ServiceInstallStatus,
  SplitDnsRule,
  StagedUpdateInfo,
  TargetMode,
  UserBundle,
} from "../types/ipc";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

let mockApiPromise: Promise<typeof import("./mockApi").mockApi> | null = null;
function loadMockApi(): Promise<typeof import("./mockApi").mockApi> {
  mockApiPromise ??= import("./mockApi").then((m) => m.mockApi);
  return mockApiPromise;
}

export const api = {
  getFullStatus: async (): Promise<FullStatusPayload> =>
    isTauriRuntime() ? invoke("get_full_status") : (await loadMockApi()).getFullStatus(),

  getCatalog: async (): Promise<ResolverCatalog> =>
    isTauriRuntime() ? invoke("get_catalog") : (await loadMockApi()).getCatalog(),

  syncCatalog: async (): Promise<ResolverCatalog> =>
    isTauriRuntime() ? invoke("sync_catalog") : (await loadMockApi()).syncCatalog(),

  saveSettings: async (settings: AppSettings): Promise<AppSettings> =>
    isTauriRuntime()
      ? invoke("save_settings", { settings })
      : (await loadMockApi()).saveSettings(settings),

  addPersonalResolver: async (input: AddPersonalResolverInput): Promise<ResolverCatalog> =>
    isTauriRuntime()
      ? invoke("add_personal_resolver", { input })
      : (await loadMockApi()).addPersonalResolver(input),

  deleteCustomResolver: async (resolverId: string): Promise<ResolverCatalog> =>
    isTauriRuntime()
      ? invoke("delete_custom_resolver", { resolverId })
      : (await loadMockApi()).deleteCustomResolver(resolverId),

  getSplitRules: async (): Promise<SplitDnsRule[]> =>
    isTauriRuntime() ? invoke("get_split_rules") : (await loadMockApi()).getSplitRules(),

  saveSplitRules: async (rules: SplitDnsRule[]): Promise<SplitDnsRule[]> =>
    isTauriRuntime()
      ? invoke("save_split_rules", { rules })
      : (await loadMockApi()).saveSplitRules(rules),

  runAvailabilityCheck: async (
    goal: ProbeGoal = "auto",
    timeoutSecs = 3,
  ): Promise<AvailabilityMatrix> =>
    isTauriRuntime()
      ? invoke("run_availability_check", { goal, timeoutSecs })
      : (await loadMockApi()).runAvailabilityCheck(goal),

  runE2eProbe: async (resolverId: string, domains?: string[]): Promise<DeepProbeReport> =>
    isTauriRuntime()
      ? invoke("run_e2e_probe", { resolverId, domains })
      : (await loadMockApi()).runE2eProbe(resolverId, domains),

  runBrowserAudit: async (): Promise<BrowserDnsFinding[]> =>
    isTauriRuntime() ? invoke("run_browser_audit") : (await loadMockApi()).runBrowserAudit(),

  setBrowserDnsPolicy: async (
    browserId: string,
    mode: BrowserPolicyMode,
    opts?: { resolverId?: string; dohUrl?: string },
  ): Promise<BrowserDnsFinding[]> =>
    isTauriRuntime()
      ? invoke("set_browser_dns_policy", {
          browserId,
          mode,
          resolverId: opts?.resolverId ?? null,
          dohUrl: opts?.dohUrl ?? null,
        })
      : (await loadMockApi()).setBrowserDnsPolicy(browserId, mode, opts),

  runCaptivePortalCheck: async (): Promise<CaptivePortalStatus> =>
    isTauriRuntime()
      ? invoke("run_captive_portal_check")
      : (await loadMockApi()).runCaptivePortalCheck(),

  applyResolver: async (
    resolverId: string,
    opts?: { targetMode?: TargetMode; cleanNrpt?: boolean; dryRun?: boolean },
  ): Promise<ApplyOutcome> =>
    isTauriRuntime()
      ? invoke("apply_resolver", {
          resolverId,
          targetMode: opts?.targetMode ?? null,
          cleanNrpt: opts?.cleanNrpt ?? false,
          dryRun: opts?.dryRun ?? false,
        })
      : (await loadMockApi()).applyResolver(resolverId, opts),

  panicReset: async (dryRun = false): Promise<ApplyOutcome> =>
    isTauriRuntime() ? invoke("panic_reset", { dryRun }) : (await loadMockApi()).panicReset(dryRun),

  pauseForCaptivePortal: async (minutes = 5): Promise<ApplyOutcome> =>
    isTauriRuntime()
      ? invoke("pause_for_captive_portal", { minutes })
      : (await loadMockApi()).pauseForCaptivePortal(),

  resumeFromCaptivePause: async (): Promise<ApplyOutcome> =>
    isTauriRuntime()
      ? invoke("resume_from_captive_pause")
      : (await loadMockApi()).resumeFromCaptivePause(),

  startSplitDnsProxy: async (): Promise<ProxyStats> =>
    isTauriRuntime() ? invoke("start_split_dns_proxy") : (await loadMockApi()).startSplitDnsProxy(),

  stopSplitDnsProxy: async (): Promise<boolean> =>
    isTauriRuntime() ? invoke("stop_split_dns_proxy") : (await loadMockApi()).stopSplitDnsProxy(),

  getQueryLog: async (limit = 200): Promise<QueryLogPayload> =>
    isTauriRuntime() ? invoke("get_query_log", { limit }) : (await loadMockApi()).getQueryLog(),

  setQueryLogPaused: async (paused: boolean): Promise<void> =>
    isTauriRuntime()
      ? invoke("set_query_log_paused", { paused })
      : (await loadMockApi()).setQueryLogPaused(),

  clearQueryLog: async (): Promise<void> =>
    isTauriRuntime() ? invoke("clear_query_log") : (await loadMockApi()).clearQueryLog(),

  cleanNrpt: async (): Promise<number> =>
    isTauriRuntime() ? invoke("clean_nrpt") : (await loadMockApi()).cleanNrpt(),

  listBackups: async (): Promise<BackupSnapshot[]> =>
    isTauriRuntime() ? invoke("list_backups") : (await loadMockApi()).listBackups(),

  restoreBackup: async (backupId: string, restoreNrpt = false): Promise<ApplyOutcome> =>
    isTauriRuntime()
      ? invoke("restore_backup", { backupId, restoreNrpt })
      : (await loadMockApi()).restoreBackup(backupId),

  installBackgroundService: async (): Promise<ServiceInstallStatus> =>
    isTauriRuntime()
      ? invoke("install_background_service")
      : (await loadMockApi()).installBackgroundService(),

  uninstallBackgroundService: async (): Promise<ServiceInstallStatus> =>
    isTauriRuntime()
      ? invoke("uninstall_background_service")
      : (await loadMockApi()).uninstallBackgroundService(),

  exportUserConfig: async (): Promise<UserBundle> =>
    isTauriRuntime() ? invoke("export_user_config") : (await loadMockApi()).exportUserConfig(),

  importUserConfig: async (bundle: UserBundle): Promise<void> =>
    isTauriRuntime()
      ? invoke("import_user_config", { bundle })
      : (await loadMockApi()).importUserConfig(bundle),

  checkAppUpdate: async (): Promise<ReleaseUpdateInfo> =>
    isTauriRuntime() ? invoke("check_app_update") : (await loadMockApi()).checkAppUpdate(),

  downloadAppUpdate: async (): Promise<StagedUpdateInfo> =>
    isTauriRuntime() ? invoke("download_app_update") : (await loadMockApi()).downloadAppUpdate(),

  installDownloadedUpdate: async (): Promise<void> =>
    isTauriRuntime()
      ? invoke("install_downloaded_update")
      : (await loadMockApi()).installDownloadedUpdate(),

  openReleaseUrl: async (url: string): Promise<void> =>
    isTauriRuntime()
      ? invoke("open_release_url", { url })
      : (await loadMockApi()).openReleaseUrl(url),

  startWindowDrag: async (): Promise<void> =>
    isTauriRuntime() ? invoke("start_window_drag") : (await loadMockApi()).startWindowDrag(),
};
