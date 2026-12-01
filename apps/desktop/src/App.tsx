import React, { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { MESSAGES } from "./i18n/messages";
import { useTheme } from "./hooks/useTheme";
import { api, isTauriRuntime } from "./lib/tauriApi";
import { Sidebar, type NavTab } from "./components/Sidebar";
import { Topbar } from "./components/Topbar";
import { CommandPalette } from "./components/CommandPalette";
import { AddResolverModal } from "./components/AddResolverModal";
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
  const [busyId, setBusyId] = useState<string | null>(null);
  const [dryRunPreview, setDryRunPreview] = useState<ApplyOutcome | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [toast, setToast] = useState<{ kind: "ok" | "err"; text: string } | null>(null);

  const { theme, systemScheme, resolvedScheme, setTheme, toggleQuickTheme } = useTheme("dark");

  const showToast = useCallback((kind: "ok" | "err", text: string) => {
    setToast({ kind, text });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const id = window.setTimeout(() => setToast(null), 4200);
    return () => window.clearTimeout(id);
  }, [toast]);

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
    void loadAll();
  }, [loadAll]);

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
        showToast("ok", [`Applied ${id}`, ...outcome.warnings].join(" "));
        await loadAll();
      } else {
        showToast("err", outcome.error ?? "Apply failed");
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
        showToast("ok", "DHCP DNS restored & cache flushed");
        await loadAll();
      } else {
        showToast("err", out.error ?? "Reset failed");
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
        showToast("ok", "DNS profile resumed");
      } else {
        await api.pauseForCaptivePortal(5);
        showToast("ok", "Paused for Captive Portal (5 min)");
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
      showToast("ok", `Probed ${res.results.length} resolvers in ${res.durationMs} ms`);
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
    showToast("ok", "Personal DoH resolver saved");
  };

  const handleDeleteCustom = async (id: string) => {
    const nextCatalog = await api.deleteCustomResolver(id);
    setCatalog(nextCatalog);
    showToast("ok", "Custom resolver removed");
  };

  const handleInstallService = async () => {
    try {
      await api.installBackgroundService();
      showToast("ok", "DNSPlaneService installed & running");
      await loadAll();
    } catch (err) {
      showToast("err", String(err));
    }
  };

  const handleUninstallService = async () => {
    try {
      await api.uninstallBackgroundService();
      showToast("ok", "DNSPlaneService uninstalled");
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
    showToast("ok", "Exported dnsplane-config.json");
  };

  const handleImportBundle = async (bundle: UserBundle) => {
    try {
      await api.importUserConfig(bundle);
      showToast("ok", "Configuration imported");
      await loadAll();
    } catch (err) {
      showToast("err", String(err));
    }
  };

  const eventHandlersRef = useRef({
    autoWatchNetwork: true,
    captivePaused: false,
    loadAll,
    handleProbeAll,
    handleToggleCaptivePause,
    handlePanicReset,
  });
  eventHandlersRef.current = {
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
                  showToast("ok", "Split-DNS rules saved");
                }}
                onStartProxy={async () => {
                  try {
                    await api.startSplitDnsProxy();
                    showToast("ok", "Split-DNS proxy started");
                    await loadAll();
                  } catch (err) {
                    showToast("err", String(err));
                  }
                }}
                onStopProxy={async () => {
                  await api.stopSplitDnsProxy();
                  showToast("ok", "Split-DNS proxy stopped");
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
                    showToast("ok", `Cleaned ${n} flagged NRPT rule(s)`);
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
                    showToast("ok", [`Restored backup ${id}`, ...outcome.warnings].join(" "));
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
                    showToast("ok", `Catalog synced (${next.resolvers.length} resolvers)`);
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

      {/* Quiet status toast */}
      {toast && (
        <div
          role="status"
          style={{
            backgroundColor: toast.kind === "ok" ? "var(--surface-bg)" : "var(--error-bg)",
            border: `1px solid ${toast.kind === "ok" ? "var(--border-strong)" : "var(--error)"}`,
            color: toast.kind === "ok" ? "var(--text-primary)" : "var(--error)",
            borderRadius: "var(--control-radius)",
          }}
          className="fixed bottom-4 right-4 px-3.5 py-2 text-[12.5px] shadow-lg z-50"
        >
          {toast.text}
        </div>
      )}
    </div>
  );
};
