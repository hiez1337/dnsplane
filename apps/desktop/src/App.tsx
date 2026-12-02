import type React from "react";
import { useCallback, useEffect, useRef, useState } from "react";
import { AlertCircle, RefreshCw } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { MESSAGES } from "./i18n/messages";
import { useTheme } from "./hooks/useTheme";
import { useUpdater } from "./hooks/useUpdater";
import { api, isTauriRuntime } from "./lib/tauriApi";
import { Sidebar, type NavTab } from "./components/Sidebar";
import { Topbar } from "./components/Topbar";
import { CommandPalette } from "./components/CommandPalette";
import { AddResolverModal } from "./components/AddResolverModal";
import {
  ToastHost,
  type ToastAction,
  type ToastItem,
  type ToastKind,
} from "./components/ToastHost";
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
  ResolverCatalog,
  SplitDnsRule,
  UserBundle,
} from "./types/ipc";

function pickValidResolverId(currentId: string, catalog: ResolverCatalog): string {
  if (currentId && catalog.resolvers.some((r) => r.id === currentId)) {
    return currentId;
  }
  return catalog.resolvers.find((r) => r.id === "geohide")?.id ?? catalog.resolvers[0]?.id ?? "";
}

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
  const [deepResolverId, setDeepResolverId] = useState("");
  const [browsers, setBrowsers] = useState<BrowserDnsFinding[]>([]);
  const [captive, setCaptive] = useState<CaptivePortalStatus | null>(null);

  const [refreshing, setRefreshing] = useState(false);
  const [initialLoadDone, setInitialLoadDone] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [probingMatrix, setProbingMatrix] = useState(false);
  const [probingDeep, setProbingDeep] = useState(false);
  const [auditingBrowsers, setAuditingBrowsers] = useState(false);
  const [browserPolicyBusyId, setBrowserPolicyBusyId] = useState<string | null>(null);
  const [checkingCaptive, setCheckingCaptive] = useState(false);
  const [syncingCatalog, setSyncingCatalog] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [dryRunPreview, setDryRunPreview] = useState<ApplyOutcome | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const toastIdRef = useRef(1);
  const loadReqIdRef = useRef(0);
  const deepProbeReqIdRef = useRef(0);
  const themeSyncedOnceRef = useRef(false);
  const busyIdRef = useRef<string | null>(null);
  const statusRef = useRef<FullStatusPayload | null>(status);

  useEffect(() => {
    statusRef.current = status;
  }, [status]);

  const setBusy = useCallback((id: string | null) => {
    busyIdRef.current = id;
    setBusyId(id);
  }, []);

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

  const handleOpenExternalUrl = useCallback(
    async (url: string) => {
      try {
        await api.openReleaseUrl(url);
      } catch (err) {
        showToast("err", String(err));
      }
    },
    [showToast],
  );

  const navigateToSettings = useCallback(() => {
    setActiveTab("settings");
  }, []);

  const lang = status?.settings.language ?? "ru";
  const t = MESSAGES[lang];
  const resolvers = catalog?.resolvers ?? [];
  const activeResolverName =
    resolvers.find((r) => r.id === status?.settings.activeResolverId)?.name ?? null;

  const loadAll = useCallback(
    async (opts?: { syncTheme?: boolean }) => {
      const reqId = ++loadReqIdRef.current;
      setRefreshing(true);
      try {
        const [st, cat, rl, bks, qlog] = await Promise.all([
          api.getFullStatus(),
          api.getCatalog(),
          api.getSplitRules(),
          api.listBackups().catch((err) => {
            showToast("err", String(err));
            return null;
          }),
          api.getQueryLog(120),
        ]);
        if (reqId !== loadReqIdRef.current) return;
        setLoadError(null);
        setStatus(st);
        setCatalog(cat);
        setRules(rl);
        if (bks !== null) setBackups(bks);
        setQueryLog(qlog);
        setDeepResolverId((prev) => pickValidResolverId(prev, cat));
        if (opts?.syncTheme || !themeSyncedOnceRef.current) {
          themeSyncedOnceRef.current = true;
          setTheme(st.settings.theme);
        }
      } catch (err) {
        if (reqId !== loadReqIdRef.current) return;
        const msg = String(err);
        setLoadError(msg);
        showToast("err", msg);
      } finally {
        if (reqId === loadReqIdRef.current) {
          setRefreshing(false);
          setInitialLoadDone(true);
        }
      }
    },
    [setTheme, showToast],
  );

  useEffect(() => {
    let cancelled = false;
    void Promise.resolve().then(() => {
      if (!cancelled) void loadAll({ syncTheme: true });
    });
    return () => {
      cancelled = true;
    };
  }, [loadAll]);

  const {
    checkingUpdate,
    updateInfo,
    updatePhase,
    updateProgress,
    updateError,
    stagedUpdate,
    handleCheckUpdate,
    handleDownloadUpdate,
    handleInstallUpdate,
  } = useUpdater({
    t,
    showToast,
    onNavigateToSettings: navigateToSettings,
    onOpenExternalUrl: handleOpenExternalUrl,
    readyForStartupCheck: initialLoadDone,
  });

  const handleUpdateSettings = useCallback(
    async (patch: Partial<AppSettings>) => {
      const current = statusRef.current;
      if (!current) return;
      const next: AppSettings = { ...current.settings, ...patch };
      try {
        const saved = await api.saveSettings(next);
        setStatus((prev) => (prev ? { ...prev, settings: saved } : prev));
      } catch (err) {
        showToast("err", String(err));
      }
    },
    [showToast],
  );

  const handleToggleQuickTheme = useCallback(() => {
    const next = toggleQuickTheme();
    void handleUpdateSettings({ theme: next });
  }, [handleUpdateSettings, toggleQuickTheme]);

  // Global keyboard shortcuts: Ctrl+K (palette), Ctrl+Alt+A (theme toggle)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((prev) => !prev);
      } else if (e.ctrlKey && e.altKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        handleToggleQuickTheme();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleToggleQuickTheme]);

  const handleApplyResolver = useCallback(
    async (id: string, dryRun = false) => {
      if (busyIdRef.current !== null) return;
      setBusy(id);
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
        setBusy(null);
      }
    },
    [loadAll, setBusy, showToast, t.toasts.appliedResolver, t.toasts.applyFailed],
  );

  const handlePanicReset = useCallback(async () => {
    if (busyIdRef.current !== null) return;
    setBusy("panic");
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
      setBusy(null);
    }
  }, [loadAll, setBusy, showToast, t.toasts.dhcpRestored, t.toasts.resetFailed]);

  const handleToggleCaptivePause = useCallback(async () => {
    const current = statusRef.current;
    if (!current || busyIdRef.current !== null) return;
    setBusy("captive");
    try {
      const outcome = current.captivePaused
        ? await api.resumeFromCaptivePause()
        : await api.pauseForCaptivePortal(5);
      if (outcome.success) {
        const baseMsg = current.captivePaused ? t.toasts.captiveResumed : t.toasts.captivePaused;
        showToast("ok", [baseMsg, ...outcome.warnings].join(" "));
        await loadAll();
      } else {
        showToast("err", outcome.error ?? t.toasts.captiveFailed);
      }
    } catch (err) {
      showToast("err", String(err));
    } finally {
      setBusy(null);
    }
  }, [
    loadAll,
    setBusy,
    showToast,
    t.toasts.captiveFailed,
    t.toasts.captivePaused,
    t.toasts.captiveResumed,
  ]);

  const handleProbeAll = useCallback(async () => {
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
  }, [showToast, t.toasts.probedAll]);

  const handleDeepProbe = useCallback(
    async (id: string, domains?: string[]) => {
      if (!id) return;
      const reqId = ++deepProbeReqIdRef.current;
      setDeepResolverId(id);
      setActiveTab("diagnostics");
      setProbingDeep(true);
      try {
        const rep = await api.runE2eProbe(id, domains);
        if (reqId !== deepProbeReqIdRef.current) return;
        setDeepReport(rep);
      } catch (err) {
        if (reqId !== deepProbeReqIdRef.current) return;
        showToast("err", String(err));
      } finally {
        if (reqId === deepProbeReqIdRef.current) {
          setProbingDeep(false);
        }
      }
    },
    [showToast],
  );

  const handleAddPersonal = useCallback(
    async (input: AddPersonalResolverInput) => {
      const nextCatalog = await api.addPersonalResolver(input);
      setCatalog(nextCatalog);
      showToast("ok", t.toasts.personalSaved);
    },
    [showToast, t.toasts.personalSaved],
  );

  const handleDeleteCustom = useCallback(
    async (id: string) => {
      if (busyIdRef.current !== null) return;
      setBusy(`delete-${id}`);
      try {
        const nextCatalog = await api.deleteCustomResolver(id);
        setCatalog(nextCatalog);
        setDeepResolverId((prev) => pickValidResolverId(prev === id ? "" : prev, nextCatalog));
        if (statusRef.current?.settings.activeResolverId === id) {
          setStatus((prev) =>
            prev ? { ...prev, settings: { ...prev.settings, activeResolverId: null } } : prev,
          );
        }
        showToast("ok", t.toasts.customDeleted);
      } catch (err) {
        showToast("err", String(err));
      } finally {
        setBusy(null);
      }
    },
    [setBusy, showToast, t.toasts.customDeleted],
  );

  const handleInstallService = useCallback(async () => {
    if (busyIdRef.current !== null) return;
    setBusy("service-install");
    try {
      await api.installBackgroundService();
      showToast("ok", t.toasts.serviceInstalled);
      await loadAll();
    } catch (err) {
      showToast("err", String(err));
    } finally {
      setBusy(null);
    }
  }, [loadAll, setBusy, showToast, t.toasts.serviceInstalled]);

  const handleUninstallService = useCallback(async () => {
    if (busyIdRef.current !== null) return;
    setBusy("service-uninstall");
    try {
      await api.uninstallBackgroundService();
      showToast("ok", t.toasts.serviceUninstalled);
      await loadAll();
    } catch (err) {
      showToast("err", String(err));
    } finally {
      setBusy(null);
    }
  }, [loadAll, setBusy, showToast, t.toasts.serviceUninstalled]);

  const handleExportBundle = useCallback(async () => {
    try {
      const bundle = await api.exportUserConfig();
      const blob = new Blob([JSON.stringify(bundle, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "dnsplane-config.json";
      a.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      showToast("ok", t.toasts.configExported);
    } catch (err) {
      showToast("err", String(err));
    }
  }, [showToast, t.toasts.configExported]);

  const handleImportBundle = useCallback(
    async (bundle: UserBundle) => {
      try {
        await api.importUserConfig(bundle);
        showToast("ok", t.toasts.configImported);
        await loadAll({ syncTheme: true });
      } catch (err) {
        showToast("err", String(err));
      }
    },
    [loadAll, showToast, t.toasts.configImported],
  );

  const closePalette = useCallback(() => setPaletteOpen(false), []);
  const closeAddModal = useCallback(() => setAddModalOpen(false), []);

  // Poll Split-DNS Live Query Log + proxy stats every 2s when visible, running, and unpaused
  const proxyRunning = Boolean(status?.proxyStats?.running);
  useEffect(() => {
    if (activeTab !== "split-dns" || !proxyRunning || queryLog.paused) return;
    let cancelled = false;
    let inFlight = false;

    const poll = async () => {
      if (cancelled || inFlight) return;
      inFlight = true;
      try {
        const [qlog, st] = await Promise.all([api.getQueryLog(120), api.getFullStatus()]);
        if (cancelled) return;
        setQueryLog(qlog);
        setStatus((prev) => (prev ? { ...prev, proxyStats: st.proxyStats } : prev));
      } catch {
        // Ignore transient poll errors; next tick retries silently
      } finally {
        inFlight = false;
      }
    };

    const timer = window.setInterval(() => {
      void poll();
    }, 2000);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [activeTab, proxyRunning, queryLog.paused]);

  const eventHandlersRef = useRef({
    autoWatchNetwork: true,
    captivePaused: false,
    loadAll,
    handleProbeAll,
    handleToggleCaptivePause,
    handlePanicReset,
  });

  useEffect(() => {
    eventHandlersRef.current = {
      autoWatchNetwork: status?.settings.autoWatchNetwork ?? true,
      captivePaused: Boolean(status?.captivePaused),
      loadAll,
      handleProbeAll,
      handleToggleCaptivePause,
      handlePanicReset,
    };
  }, [
    status?.settings.autoWatchNetwork,
    status?.captivePaused,
    loadAll,
    handleProbeAll,
    handleToggleCaptivePause,
    handlePanicReset,
  ]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    let networkDebounceTimer: number | undefined;
    let statusDebounceTimer: number | undefined;
    const unlisteners: Array<() => void> = [];

    const register = (promise: Promise<() => void>) => {
      void promise
        .then((fn) => {
          if (disposed) {
            fn();
          } else {
            unlisteners.push(fn);
          }
        })
        .catch(() => {});
    };

    register(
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
    );

    register(
      listen("network-changed", () => {
        const h = eventHandlersRef.current;
        if (!h.autoWatchNetwork) return;
        window.clearTimeout(networkDebounceTimer);
        networkDebounceTimer = window.setTimeout(() => {
          void h.loadAll();
        }, 600);
      }),
    );

    register(
      listen("status-changed", () => {
        const h = eventHandlersRef.current;
        window.clearTimeout(statusDebounceTimer);
        statusDebounceTimer = window.setTimeout(() => {
          void h.loadAll();
        }, 150);
      }),
    );

    return () => {
      disposed = true;
      window.clearTimeout(networkDebounceTimer);
      window.clearTimeout(statusDebounceTimer);
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  const needsStatus =
    activeTab === "overview" ||
    activeTab === "split-dns" ||
    activeTab === "nrpt-backups" ||
    activeTab === "settings";

  return (
    <div className="flex h-full w-full overflow-hidden">
      <Sidebar
        compact={compact}
        onSearch={() => setPaletteOpen(true)}
        activeTab={activeTab}
        onSelect={setActiveTab}
        t={t}
        flaggedNrptCount={status?.nrpt.flaggedCount ?? 0}
        proxyRunning={proxyRunning}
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
          onToggleTheme={handleToggleQuickTheme}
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
          pageName={
            t.nav[
              activeTab === "split-dns"
                ? "splitDns"
                : activeTab === "nrpt-backups"
                  ? "nrptBackups"
                  : activeTab
            ]
          }
          onRefresh={() => void loadAll()}
          refreshing={refreshing}
          busy={busyId !== null}
          vpnActive={Boolean(status?.network.vpn.active)}
          proxyRunning={proxyRunning}
          captivePaused={Boolean(status?.captivePaused)}
          onToggleCaptivePause={() => void handleToggleCaptivePause()}
          onPanicReset={() => void handlePanicReset()}
          isElevated={Boolean(status?.network.isElevated)}
        />

        <main className="dp-workspace flex-1 overflow-y-auto scroller">
          <div className="max-w-6xl mx-auto">
            {status === null && !refreshing && needsStatus && (
              <section
                role="alert"
                className="dp-card p-6 max-w-lg mx-auto mt-10 space-y-3 text-center"
              >
                <div className="flex items-center justify-center gap-2 text-[14px] font-semibold">
                  <AlertCircle size={16} style={{ color: "var(--error)" }} />
                  <span>{t.startup.loadFailedTitle}</span>
                </div>
                {loadError && (
                  <p
                    className="mono text-[12px] m-0 break-words selectable"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {loadError}
                  </p>
                )}
                <div className="pt-1">
                  <button
                    type="button"
                    onClick={() => void loadAll({ syncTheme: true })}
                    className="dp-btn dp-btn-primary"
                  >
                    <RefreshCw size={13} />
                    {t.startup.retry}
                  </button>
                </div>
              </section>
            )}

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
                  try {
                    await api.stopSplitDnsProxy();
                    showToast("ok", t.toasts.splitProxyStopped);
                    await loadAll();
                  } catch (err) {
                    showToast("err", String(err));
                  }
                }}
                onToggleLogPause={async (paused) => {
                  try {
                    await api.setQueryLogPaused(paused);
                    setQueryLog((prev) => ({ ...prev, paused }));
                  } catch (err) {
                    showToast("err", String(err));
                  }
                }}
                onClearLog={async () => {
                  try {
                    await api.clearQueryLog();
                    setQueryLog((prev) => ({ ...prev, events: [] }));
                  } catch (err) {
                    showToast("err", String(err));
                  }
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
                  } catch (err) {
                    showToast("err", String(err));
                  } finally {
                    setAuditingBrowsers(false);
                  }
                }}
                browserPolicyBusyId={browserPolicyBusyId}
                onSetBrowserPolicy={async (
                  browserId: string,
                  mode: BrowserPolicyMode,
                  resolverId?: string,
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
                  } catch (err) {
                    showToast("err", String(err));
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
                  if (busyIdRef.current !== null) return;
                  setBusy("nrpt");
                  try {
                    const n = await api.cleanNrpt();
                    showToast("ok", `${t.toasts.nrptCleaned}: ${n}`);
                    await loadAll();
                  } catch (err) {
                    showToast("err", String(err));
                  } finally {
                    setBusy(null);
                  }
                }}
                onRestoreBackup={async (id, restoreNrpt) => {
                  if (busyIdRef.current !== null) return;
                  setBusy(id);
                  try {
                    const outcome = await api.restoreBackup(id, restoreNrpt);
                    if (outcome.success) {
                      showToast(
                        "ok",
                        [`${t.toasts.backupRestored} ${id}`, ...outcome.warnings].join(" "),
                      );
                      await loadAll();
                    } else {
                      showToast("err", outcome.error ?? t.toasts.restoreFailed);
                    }
                  } catch (err) {
                    showToast("err", String(err));
                  } finally {
                    setBusy(null);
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
                    setDeepResolverId((prev) => pickValidResolverId(prev, next));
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
                onOpenReleaseUrl={handleOpenExternalUrl}
              />
            )}
          </div>
        </main>
      </div>

      {/* Native <dialog closedby="any"> modals */}
      <CommandPalette
        open={paletteOpen}
        onClose={closePalette}
        t={t}
        resolvers={resolvers}
        onNavigate={setActiveTab}
        onApplyResolver={(id) => void handleApplyResolver(id, false)}
        onPanicReset={() => void handlePanicReset()}
        onProbeAll={() => void handleProbeAll()}
      />

      <AddResolverModal
        open={addModalOpen}
        onClose={closeAddModal}
        onSubmit={handleAddPersonal}
        t={t}
      />

      <ToastHost toasts={toasts} onDismiss={dismissToast} dismissLabel={t.toasts.dismiss} />
    </div>
  );
};
