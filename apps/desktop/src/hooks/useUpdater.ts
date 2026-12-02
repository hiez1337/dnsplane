import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { Messages } from "../i18n/messages";
import type { ToastAction, ToastKind } from "../components/ToastHost";
import { api, isTauriRuntime } from "../lib/tauriApi";
import type { ReleaseUpdateInfo, StagedUpdateInfo, UpdateProgressEvent } from "../types/ipc";

export type UpdatePhase =
  | "idle"
  | "downloading"
  | "verifying"
  | "extracting"
  | "downloaded"
  | "installing"
  | "error";

interface UseUpdaterOptions {
  t: Messages;
  showToast: (kind: ToastKind, text: string, action?: ToastAction) => void;
  onNavigateToSettings: () => void;
  onOpenExternalUrl: (url: string) => Promise<void>;
  /** Set to true once initial app status/settings have loaded (or settled) so startup toast uses the right language. */
  readyForStartupCheck: boolean;
}

export function useUpdater({
  t,
  showToast,
  onNavigateToSettings,
  onOpenExternalUrl,
  readyForStartupCheck,
}: UseUpdaterOptions) {
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<ReleaseUpdateInfo | null>(null);
  const [updatePhase, setUpdatePhase] = useState<UpdatePhase>("idle");
  const [updateProgress, setUpdateProgress] = useState<UpdateProgressEvent | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [stagedUpdate, setStagedUpdate] = useState<StagedUpdateInfo | null>(null);

  const tRef = useRef(t);
  const updateInfoRef = useRef<ReleaseUpdateInfo | null>(updateInfo);
  const startupCheckedRef = useRef(false);

  useEffect(() => {
    tRef.current = t;
    updateInfoRef.current = updateInfo;
  }, [t, updateInfo]);

  // Startup update check waits until initial status/language has settled
  useEffect(() => {
    if (!readyForStartupCheck || startupCheckedRef.current) return;
    startupCheckedRef.current = true;
    let active = true;

    void api
      .checkAppUpdate()
      .then((info) => {
        if (!active) return;
        setUpdateInfo(info);
        if (info.hasUpdate) {
          const curT = tRef.current;
          showToast("info", `${curT.settings.updateAvailableToast} v${info.latestVersion}`, {
            label: curT.settings.goToUpdate,
            onClick: onNavigateToSettings,
          });
        }
      })
      .catch(() => {});

    return () => {
      active = false;
    };
  }, [readyForStartupCheck, showToast, onNavigateToSettings]);

  // Listen to backend download/verify/extract progress events
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    let unlisten: (() => void) | null = null;

    void listen<UpdateProgressEvent>("update-progress", (event) => {
      const payload = event.payload;
      setUpdateProgress(payload);
      if (payload.status === "error") {
        setUpdatePhase("error");
        if (payload.message) setUpdateError(payload.message);
      } else {
        setUpdatePhase(payload.status);
      }
    })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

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

  const handleDownloadUpdate = useCallback(
    async (infoOverride?: ReleaseUpdateInfo) => {
      const targetInfo = infoOverride ?? updateInfoRef.current;
      setUpdatePhase("downloading");
      setUpdateError(null);
      setUpdateProgress({
        status: "downloading",
        version: targetInfo?.latestVersion ?? "",
        downloadedBytes: 0,
        totalBytes: targetInfo?.assetSize ?? null,
        percent: 0,
      });
      try {
        const staged = await api.downloadAppUpdate();
        setStagedUpdate(staged);
        setUpdatePhase("downloaded");
        setUpdateProgress({
          status: "downloaded",
          version: staged.version,
          downloadedBytes: targetInfo?.assetSize ?? 0,
          totalBytes: targetInfo?.assetSize ?? null,
          percent: 100,
        });
        const curT = tRef.current;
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
    },
    [handleInstallUpdate, showToast],
  );

  const handleCheckUpdate = useCallback(async () => {
    setCheckingUpdate(true);
    try {
      const info = await api.checkAppUpdate();
      setUpdateInfo(info);
      setStagedUpdate((prev) => {
        if (prev && prev.version !== info.latestVersion) {
          setUpdatePhase("idle");
          setUpdateProgress(null);
          return null;
        }
        return prev;
      });
      const curT = tRef.current;
      if (info.hasUpdate) {
        showToast("info", `${curT.settings.updateAvailable}: v${info.latestVersion}`, {
          label: info.assetUrl ? curT.settings.downloadUpdate : curT.settings.openRelease,
          onClick: () => {
            if (info.assetUrl) {
              onNavigateToSettings();
              void handleDownloadUpdate(info);
            } else {
              void onOpenExternalUrl(info.releaseUrl);
            }
          },
        });
      } else {
        showToast("ok", `${curT.settings.upToDate} (v${info.currentVersion})`);
      }
    } catch (err) {
      showToast("err", `${tRef.current.settings.updateCheckFailed}: ${String(err)}`);
    } finally {
      setCheckingUpdate(false);
    }
  }, [handleDownloadUpdate, onNavigateToSettings, onOpenExternalUrl, showToast]);

  return {
    checkingUpdate,
    updateInfo,
    updatePhase,
    updateProgress,
    updateError,
    stagedUpdate,
    handleCheckUpdate,
    handleDownloadUpdate,
    handleInstallUpdate,
  };
}
