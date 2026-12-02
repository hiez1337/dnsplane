import React, { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { MESSAGES } from "./i18n/messages";
import { useTheme } from "./hooks/useTheme";
import { api, isTauriRuntime } from "./lib/tauriApi";
import { Sidebar, type NavTab } from "./components/Sidebar";
import { Topbar } from "./components/Topbar";
import { CommandPalette } from "./components/CommandPalette";
import { AddResolverModal } from "./components/AddResolverModal";
import { ToastHost, type ToastAction, type ToastItem, type ToastKind } from "./components/ToastHost";
import { OverviewView } from "./views/OverviewView";
import { ResolversView } from "./views/ResolversView";
import { SplitDnsView } from "./views/SplitDnsView";
import { DiagnosticsView } from "./views/DiagnosticsView";
import { NrptBackupsView } from "./views/NrptBackupsView";
import { SettingsView } from "./views/SettingsView";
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
  QueryLogPayload,
  ReleaseUpdateInfo,
  ResolverCatalog,
  SplitDnsRule,
  StagedUpdateInfo,
  UpdateProgressEvent,
  UserBundle,
} from "./types/ipc";

export type UpdatePhase =
  | "idle"
  | "downloading"
  | "verifying"
  | "extracting"
  | "downloaded"
  | "installing"
  | "error";

export const App: React.FC = () => {
  const [compact, setCompact] = useState(() => {
    try {
      return window.localStorage?.getItem("dnsplane.compactSidebar") === "true";
    } catch {
      return false;
    }
  });
  const [activeTab, setActiveTab] = useState<NavTab>("overview");
  const [status, setStatus] = useState<FullStatusPayload | null>(null);
  const [catalog, setCatalog] = useState<ResolverCatalog | null>(null);
  const [rules, setRules] = useState<SplitDnsRule[]>([]);
  const [backups, setBackups] = useState<BackupSnapshot[]>([]);
  const [queryLog, setQueryLog] = useState<QueryLogPayload>({ events: [], paused: false });
  const [matrix, setMatrix] = useState<AvailabilityMatrix | null>(null);
  const [deepReport, setDeepReport] = useState<DeepProbeReport | null>(null);
  const [deepResolverId, setDeepResolverId] = useState("geohide");
  const [browsers, setBrowsers] = useState<BrowserDnsFinding[]>([]);
  const [captive, setCaptive] = useState<CaptivePortalStatus | null>(null);

  const [refreshing, setRefreshing] = useState(false);
  const [probingMatrix, setProbingMatrix] = useState(false);
  const [probingDeep, setProbingDeep] = useState(false);
  const [auditingBrowsers, setAuditingBrowsers] = useState(false);
  const [browserPolicyBusyId, setBrowserPolicyBusyId] = useState<string | null>(null);
  const [checkingCaptive, setCheckingCaptive] = useState(false);
  const [syncingCatalog, setSyncingCatalog] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<ReleaseUpdateInfo | null>(null);
  const [updatePhase, setUpdatePhase] = useState<UpdatePhase>("idle");
  const [updateProgress, setUpdateProgress] = useState<UpdateProgressEvent | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [stagedUpdate, setStagedUpdate] = useState<StagedUpdateInfo | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [dryRunPreview, setDryRunPreview] = useState<ApplyOutcome | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const toastIdRef = useRef(1);

  const { theme, systemScheme, resolvedScheme, setTheme, toggleQuickTheme } = useTheme("dark");

  const showToast = useCallback((kind: ToastKind, text: string, action?: ToastAction) => {
    const now = Date.now();
    setToasts((prev) => {
      const existing = prev.find((item) => item.kind === kind && item.text === text);
      if (existing) {
        return [
          ...prev.filter((item) => item.id !== existing.id),
          { ...existing, action, createdAt: now },
        ].slice(-3);
      }
      const next: ToastItem = {
        id: toastIdRef.current++,
        kind,
        text,
        action,
        createdAt: now,
      };
      return [...prev, next].slice(-3);
    });
  }, []);

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const loadAll = useCallback(async () => {
    setRefreshing(true);
    try {
      const [st, cat, rl, bks, qlog] = await Promise.all([
        api.getFullStatus(),
        api.getCatalog(),
        api.getSplitRules(),
        api.listBackups().catch((err) => { showToast("err", String(err)); return null; }),
        api.getQueryLog(120),
      ]);
      setStatus(st);
      setCatalog(cat);
      setRules(rl);
      if (bks !== null) setBackups(bks);
      setQueryLog(qlog);
    } catch (err) {
      showToast("err", String(err));
    } finally {
      setRefreshing(false);
    }
  }, [showToast]);

  useEffect(() => {
    let active = true;
    void loadAll();
    void api
      .checkAppUpdate()
      .then((info) => {
        if (!active) return;
        setUpdateInfo(info);
        if (info.hasUpdate) {
          const curT = eventHandlersRef.current.t;
          showToast("info", `${curT.settings.updateAvailableToast} v${info.latestVersion}`, {
            label: curT.settings.goToUpdate,
            onClick: () => setActiveTab("settings"),
          });
        }
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [loadAll, showToast]);

  // Global keyboard shortcuts: Ctrl+K (palette), Ctrl+Alt+A (theme toggle)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((prev) => !prev);
      } else if (e.ctrlKey && e.altKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        toggleQuickTheme();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [toggleQuickTheme]);

  const lang = status?.settings.language ?? "ru";
  const t = MESSAGES[lang];
  const resolvers = catalog?.resolvers ?? [];
  const activeResolverName =
    resolvers.find((r) => r.id === status?.settings.activeResolverId)?.name ?? null;

  const handleUpdateSettings = async (patch: Partial<AppSettings>) => {
    if (!status) return;
    const next: AppSettings = { ...status.settings, ...patch };
    const saved = await api.saveSettings(next);
    setStatus({ ...status, settings: saved });
  };

  const handleApplyResolver = async (id: string, dryRun = false) => {
    setBusyId(id);
    try {
      const outcome = await api.applyResolver(id, { dryRun });
      if (dryRun) {
        setDryRunPreview(outcome);
        setActiveTab("overview");
      } else if (outcome.success) {
        setDryRunPreview(null);
        showToast("ok", [`${t.toasts.appliedResolver}: ${id}`, ...outcome.warnings].join(" "));
        await loadAll();
      } else {
        showToast("err", outcome.error ?? t.toasts.applyFailed);
      }
    } catch (err) {
      showToast("err", String(err));
    } finally {
      setBusyId(null);
    }
  };

  const handlePanicReset = async () => {
    setBusyId("panic");
    try {
      const out = await api.panicReset(false);
      if (out.success) {
        showToast("ok", t.toasts.dhcpRestored);
        await loadAll();
      } else {
        showToast("err", out.error ?? t.toasts.resetFailed);
      }
    } catch (err) {
      showToast("err", String(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleToggleCaptivePause = async () => {
    if (!status) return;
    try {
      if (status.captivePaused) {
        await api.resumeFromCaptivePause();
        showToast("ok", t.toasts.captiveResumed);
      } else {
        await api.pauseForCaptivePortal(5);
        showToast("ok", t.toasts.captivePaused);
      }
      await loadAll();
    } catch (err) {
      showToast("err", String(err));
    }
  };

  const handleProbeAll = async () => {
    setProbingMatrix(true);
    try {
      const res = await api.runAvailabilityCheck("auto", 3);
      setMatrix(res);
      showToast("ok", `${t.toasts.probedAll}: ${res.results.length} (${res.durationMs} ms)`);
    } catch (err) {
      showToast("err", String(err));
    } finally {
      setProbingMatrix(false);
    }
  };

  const handleDeepProbe = async (id: string, domains?: string[]) => {
    setDeepResolverId(id);
    setActiveTab("diagnostics");
    setProbingDeep(true);
    try {
      const rep = await api.runE2eProbe(id, domains);
      setDeepReport(rep);
    } catch (err) {
      showToast("err", String(err));
    } finally {
      setProbingDeep(false);
    }
  };

  const handleAddPersonal = async (input: AddPersonalResolverInput) => {
    const nextCatalog = await api.addPersonalResolver(input);
    setCatalog(nextCatalog);
    showToast("ok", t.toasts.personalSaved);
  };

  const handleDeleteCustom = async (id: string) => {
    const nextCatalog = await api.deleteCustomResolver(id);
    setCatalog(nextCatalog);
    showToast("ok", t.toasts.customDeleted);
  };

  const handleInstallService = async () => {
    try {
      await api.installBackgroundService();
      showToast("ok", t.toasts.serviceInstalled);
      await loadAll();
    } catch (err) {
      showToast("err", String(err));
    }
  };

  const handleUninstallService = async () => {
    try {
      await api.uninstallBackgroundService();
      showToast("ok", t.toasts.serviceUninstalled);
      await loadAll();
    } catch (err) {
      showToast("err", String(err));
    }
  };

  const handleExportBundle = async () => {
    const bundle = await api.exportUserConfig();
    const blob = new Blob([JSON.stringify(bundle, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "dnsplane-config.json";
    a.click();
    URL.revokeObjectURL(url);
    showToast("ok", t.toasts.configExported);
  };

  const handleImportBundle = async (bundle: UserBundle) => {
    try {
      await api.importUserConfig(bundle);
      showToast("ok", t.toasts.configImported);
      await loadAll();
    } catch (err) {
      showToast("err", String(err));
    }
  };

  const handleInstallUpdate = useCallback(async () => {
    setUpdatePhase("installing");
    setUpdateError(null);
    try {
      await api.installDownloadedUpdate();
    } catch (err) {
      const msg = String(err);
      setUpdatePhase("error");
      setUpdateError(msg);
      showToast("err", msg);
    }
  }, [showToast]);

  const handleDownloadUpdate = useCallback(async () => {
    setUpdatePhase("downloading");
    setUpdateError(null);
    setUpdateProgress({
      status: "downloading",
      version: updateInfo?.latestVersion ?? "",
      downloadedBytes: 0,
      totalBytes: updateInfo?.assetSize ?? null,
      percent: 0,
    });
    try {
      const staged = await api.downloadAppUpdate();
      setStagedUpdate(staged);
      setUpdatePhase("downloaded");
      setUpdateProgress({
        status: "downloaded",
        version: staged.version,
        downloadedBytes: updateInfo?.assetSize ?? 0,
        totalBytes: updateInfo?.assetSize ?? null,
        percent: 100,
      });
      const curT = eventHandlersRef.current.t;
      showToast("ok", `${curT.settings.updateReadyToast} (v${staged.version})`, {
        label: curT.settings.restartNow,
        onClick: () => void handleInstallUpdate(),
      });
    } catch (err) {
      const msg = String(err);
      setUpdatePhase("error");
      setUpdateError(msg);
      showToast("err", msg);
    }
  }, [handleInstallUpdate, showToast, updateInfo]);

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    try {
      const info = await api.checkAppUpdate();
      setUpdateInfo(info);
      if (stagedUpdate && stagedUpdate.version !== info.latestVersion) {
        setStagedUpdate(null);
        setUpdatePhase("idle");
        setUpdateProgress(null);
      }
      if (info.hasUpdate) {
        showToast("info", `${t.settings.updateAvailable}: v${info.latestVersion}`, {
          label: info.assetUrl ? t.settings.downloadUpdate : t.settings.openRelease,
          onClick: () => {
            if (info.assetUrl) {
              setActiveTab("settings");
              void handleDownloadUpdate();
            } else {
              void api.openReleaseUrl(info.releaseUrl);
            }
          },
        });
      } else {
        showToast("ok", `${t.settings.upToDate} (v${info.currentVersion})`);
      }
    } catch (err) {
      showToast("err", `${t.settings.updateCheckFailed}: ${String(err)}`);
    } finally {
      setCheckingUpdate(false);
    }
  };

  const eventHandlersRef = useRef({
    t,
    autoWatchNetwork: true,
    captivePaused: false,
    loadAll,
    handleProbeAll,
    handleToggleCaptivePause,
    handlePanicReset,
  });
  eventHandlersRef.current = {
    t,
    autoWatchNetwork: status?.settings.autoWatchNetwork ?? true,
    captivePaused: Boolean(status?.captivePaused),
    loadAll,
    handleProbeAll,
    handleToggleCaptivePause,
    handlePanicReset,
  };

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    let debounceTimer: number | undefined;
    const unlisteners: Array<() => void> = [];

    void Promise.all([
      listen<string>("tray-action", (event) => {
        const h = eventHandlersRef.current;
        if (event.payload === "check") {
          setActiveTab("resolvers");
          void h.handleProbeAll();
        } else if (event.payload === "pause5m") {
          if (!h.captivePaused) {
            void h.handleToggleCaptivePause();
          }
        } else if (event.payload === "panic-reset") {
          void h.handlePanicReset();
        }
      }),
      listen<UpdateProgressEvent>("update-progress", (event) => {
        const payload = event.payload;
        setUpdateProgress(payload);
        if (payload.status === "error") {
          setUpdatePhase("error");
          if (payload.message) setUpdateError(payload.message);
        } else {
          setUpdatePhase(payload.status);
        }
      }),
      listen("network-changed", () => {
        const h = eventHandlersRef.current;
        if (!h.autoWatchNetwork) return;
        window.clearTimeout(debounceTimer);
        debounceTimer = window.setTimeout(() => {
          void h.loadAll();
        }, 600);
      }),
    ]).then((fns) => {
      if (disposed) {
        fns.forEach((fn) => fn());
      } else {
        unlisteners.push(...fns);
      }
    });

    return () => {
      disposed = true;
      window.clearTimeout(debounceTimer);
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  return (
    <div className="flex h-full w-full overflow-hidden">
      <Sidebar
        compact={compact}
        onSearch={() => setPaletteOpen(true)}
        activeTab={activeTab}
        onSelect={setActiveTab}
        t={t}
        flaggedNrptCount={status?.nrpt.flaggedCount ?? 0}
        proxyRunning={Boolean(status?.proxyStats?.running)}
        activeResolverName={activeResolverName}
        hasUpdate={Boolean(updateInfo?.hasUpdate)}
      />

      <div className="flex-1 flex flex-col min-w-0 h-full overflow-hidden">
        <Topbar
          t={t}
          lang={lang}
          onToggleLanguage={() =>
            void handleUpdateSettings({ language: lang === "ru" ? "en" : "ru" })
          }
          resolvedScheme={resolvedScheme}
          onToggleTheme={toggleQuickTheme}
          compact={compact}
          onToggleSidebar={() => {
            setCompact((prev) => {
              const next = !prev;
              try {
                window.localStorage?.setItem("dnsplane.compactSidebar", String(next));
              } catch {
                // Ignore restricted storage environments
              }
              return next;
            });
          }}
          pageName={t.nav[activeTab === "split-dns" ? "splitDns" : activeTab === "nrpt-backups" ? "nrptBackups" : activeTab]}
          onRefresh={() => void loadAll()}
          refreshing={refreshing}
          vpnActive={Boolean(status?.network.vpn.active)}
          proxyRunning={Boolean(status?.proxyStats?.running)}
          captivePaused={Boolean(status?.captivePaused)}
          onToggleCaptivePause={() => void handleToggleCaptivePause()}
          onPanicReset={() => void handlePanicReset()}
          isElevated={Boolean(status?.network.isElevated)}
        />

        <main className="dp-workspace flex-1 overflow-y-auto scroller">
          <div className="max-w-6xl mx-auto">
            {status && activeTab === "overview" && (
              <OverviewView
                t={t}
                lang={lang}
                status={status}
                resolvers={resolvers}
                busyId={busyId}
                dryRunPreview={dryRunPreview}
                onDismissPreview={() => setDryRunPreview(null)}
                onApplyResolver={(id, dry) => void handleApplyResolver(id, dry)}
                onInstallService={() => void handleInstallService()}
                onUninstallService={() => void handleUninstallService()}
                onResumeCaptive={() => void handleToggleCaptivePause()}
              />
            )}

            {activeTab === "resolvers" && (
              <ResolversView
                t={t}
                lang={lang}
                resolvers={resolvers}
                activeResolverId={status?.settings.activeResolverId ?? null}
                matrix={matrix}
                probing={probingMatrix}
                busyId={busyId}
                onProbeAll={() => void handleProbeAll()}
                onApply={(id, dry) => void handleApplyResolver(id, dry)}
                onDeepProbe={(id) => void handleDeepProbe(id)}
                onOpenAddPersonal={() => setAddModalOpen(true)}
                onDeleteCustom={(id) => void handleDeleteCustom(id)}
              />
            )}

            {status && activeTab === "split-dns" && (
              <SplitDnsView
                t={t}
                status={status}
                resolvers={resolvers}
                rules={rules}
                queryLog={queryLog}
                onSaveError={(message) => showToast("err", message)}
                onSaveRules={async (next) => {
                  const saved = await api.saveSplitRules(next);
                  setRules(saved);
                  showToast("ok", t.toasts.splitRulesSaved);
                }}
                onStartProxy={async () => {
                  try {
                    await api.startSplitDnsProxy();
                    showToast("ok", t.toasts.splitProxyStarted);
                    await loadAll();
                  } catch (err) {
                    showToast("err", String(err));
                  }
                }}
                onStopProxy={async () => {
                  await api.stopSplitDnsProxy();
                  showToast("ok", t.toasts.splitProxyStopped);
                  await loadAll();
                }}
                onToggleLogPause={async (paused) => {
                  await api.setQueryLogPaused(paused);
                  setQueryLog((prev) => ({ ...prev, paused }));
                }}
                onClearLog={async () => {
                  await api.clearQueryLog();
                  setQueryLog((prev) => ({ ...prev, events: [] }));
                }}
              />
            )}

            {activeTab === "diagnostics" && (
              <DiagnosticsView
                t={t}
                lang={lang}
                resolvers={resolvers}
                selectedResolverId={deepResolverId}
                onSelectResolverId={setDeepResolverId}
                deepReport={deepReport}
                probingDeep={probingDeep}
                onRunDeepProbe={(id, domains) => void handleDeepProbe(id, domains)}
                browsers={browsers}
                auditingBrowsers={auditingBrowsers}
                onRunBrowserAudit={async () => {
                  setAuditingBrowsers(true);
                  try {
                    setBrowsers(await api.runBrowserAudit());
                  } finally {
                    setAuditingBrowsers(false);
                  }
                }}
                browserPolicyBusyId={browserPolicyBusyId}
                onSetBrowserPolicy={async (
                  browserId: string,
                  mode: BrowserPolicyMode,
                  resolverId?: string
                ) => {
                  setBrowserPolicyBusyId(browserId);
                  try {
                    const updated = await api.setBrowserDnsPolicy(browserId, mode, {
                      resolverId,
                    });
                    setBrowsers(updated);
                    showToast("ok", t.diagnostics.browserPolicyUpdatedToast);
                  } catch (err) {
                    showToast("err", String(err));
                  } finally {
                    setBrowserPolicyBusyId(null);
                  }
                }}
                captive={captive}
                checkingCaptive={checkingCaptive}
                onRunCaptiveCheck={async () => {
                  setCheckingCaptive(true);
                  try {
                    setCaptive(await api.runCaptivePortalCheck());
                  } finally {
                    setCheckingCaptive(false);
                  }
                }}
              />
            )}

            {status && activeTab === "nrpt-backups" && (
              <NrptBackupsView
                t={t}
                nrpt={status.nrpt}
                backups={backups}
                busy={busyId !== null}
                onCleanNrpt={async () => {
                  setBusyId("nrpt");
                  try {
                    const n = await api.cleanNrpt();
                    showToast("ok", `${t.toasts.nrptCleaned}: ${n}`);
                    await loadAll();
                  } catch (err) {
                    showToast("err", String(err));
                  } finally {
                    setBusyId(null);
                  }
                }}
                onRestoreBackup={async (id, restoreNrpt) => {
                  setBusyId(id);
                  try {
                    const outcome = await api.restoreBackup(id, restoreNrpt);
                    showToast("ok", [`${t.toasts.backupRestored} ${id}`, ...outcome.warnings].join(" "));
                    await loadAll();
                  } catch (err) {
                    showToast("err", String(err));
                  } finally {
                    setBusyId(null);
                  }
                }}
              />
            )}

            {status && activeTab === "settings" && (
              <SettingsView
                t={t}
                settings={status.settings}
                theme={theme}
                systemScheme={systemScheme}
                onChangeTheme={setTheme}
                onUpdateSettings={handleUpdateSettings}
                onSyncCatalog={async () => {
                  setSyncingCatalog(true);
                  try {
                    const next = await api.syncCatalog();
                    setCatalog(next);
                    showToast("ok", `${t.toasts.catalogSynced} (${next.resolvers.length})`);
                  } catch (err) {
                    showToast("err", String(err));
                  } finally {
                    setSyncingCatalog(false);
                  }
                }}
                syncingCatalog={syncingCatalog}
                onExportBundle={handleExportBundle}
                onImportBundle={handleImportBundle}
                onImportError={(msg) => showToast("err", msg)}
                updateInfo={updateInfo}
                checkingUpdate={checkingUpdate}
                updatePhase={updatePhase}
                updateProgress={updateProgress}
                updateError={updateError}
                stagedUpdate={stagedUpdate}
                onCheckUpdate={handleCheckUpdate}
                onDownloadUpdate={handleDownloadUpdate}
                onInstallUpdate={handleInstallUpdate}
                onOpenReleaseUrl={(url) => api.openReleaseUrl(url)}
              />
            )}
          </div>
        </main>
      </div>

      {/* Native <dialog closedby="any"> modals */}
      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        t={t}
        resolvers={resolvers}
        onNavigate={setActiveTab}
        onApplyResolver={(id) => void handleApplyResolver(id, false)}
        onPanicReset={() => void handlePanicReset()}
        onProbeAll={() => void handleProbeAll()}
      />

      <AddResolverModal
        open={addModalOpen}
        onClose={() => setAddModalOpen(false)}
        onSubmit={handleAddPersonal}
        t={t}
      />

      <ToastHost
        toasts={toasts}
        onDismiss={dismissToast}
        dismissLabel={t.toasts.dismiss}
      />
    </div>
  );
};
