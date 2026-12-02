import React, { useEffect, useState } from "react";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";

export type ToastKind = "ok" | "err" | "info";

export interface ToastAction {
  label: string;
  onClick: () => void;
}

export interface ToastItem {
  id: number;
  kind: ToastKind;
  text: string;
  action?: ToastAction;
  createdAt: number;
}

interface ToastHostProps {
  toasts: ToastItem[];
  onDismiss: (id: number) => void;
  dismissLabel?: string;
}

const ToastCard: React.FC<{
  toast: ToastItem;
  onDismiss: (id: number) => void;
  dismissLabel: string;
}> = ({ toast, onDismiss, dismissLabel }) => {
  const [paused, setPaused] = useState(false);

  useEffect(() => {
    if (paused) return;
    const ms = toast.kind === "err" ? 7000 : 4500;
    const timer = window.setTimeout(() => onDismiss(toast.id), ms);
    return () => window.clearTimeout(timer);
  }, [paused, toast.id, toast.kind, toast.createdAt, onDismiss]);

  return (
    <div
      role={toast.kind === "err" ? "alert" : "status"}
      data-kind={toast.kind}
      className="dp-toast"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
    >
      <div className="flex items-start gap-2 min-w-0 flex-1">
        {toast.kind === "err" ? (
          <AlertCircle size={14} className="shrink-0 mt-0.5" />
        ) : toast.kind === "info" ? (
          <Info size={14} className="shrink-0 mt-0.5" />
        ) : (
          <CheckCircle2
            size={14}
            className="shrink-0 mt-0.5"
            style={{ color: "var(--success)" }}
          />
        )}
        <div className="min-w-0 flex-1">
          <div className="break-words">{toast.text}</div>
          {toast.action && (
            <button
              type="button"
              onClick={() => {
                toast.action?.onClick();
                onDismiss(toast.id);
              }}
              className="dp-btn h-6.5 px-2 text-[11.5px] mt-1.5"
            >
              {toast.action.label}
            </button>
          )}
        </div>
      </div>

      <button
        type="button"
        onClick={() => onDismiss(toast.id)}
        aria-label={dismissLabel}
        className="dp-btn dp-btn-ghost w-6 h-6 p-0 shrink-0"
      >
        <X size={12} />
      </button>
    </div>
  );
};

export const ToastHost: React.FC<ToastHostProps> = ({
  toasts,
  onDismiss,
  dismissLabel = "Close",
}) => {
  if (toasts.length === 0) return null;
  return (
    <div className="dp-toast-stack" aria-live="polite">
      {toasts.map((toast) => (
        <ToastCard
          key={toast.id}
          toast={toast}
          onDismiss={onDismiss}
          dismissLabel={dismissLabel}
        />
      ))}
    </div>
  );
};
