import React, { useEffect, useId, useRef, useState } from "react";
import { X } from "lucide-react";
import type { AddPersonalResolverInput, PersonalProvider } from "../types/ipc";
import type { Messages } from "../i18n/messages";
import { Select } from "./Select";

interface AddResolverModalProps {
  open: boolean;
  onClose: () => void;
  onSubmit: (input: AddPersonalResolverInput) => Promise<void>;
  t: Messages;
}

export const AddResolverModal: React.FC<AddResolverModalProps> = ({
  open,
  onClose,
  onSubmit,
  t,
}) => {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const programmaticCloseRef = useRef(false);
  const titleId = useId();
  const [provider, setProvider] = useState<PersonalProvider>("nextdns");
  const [endpointOrId, setEndpointOrId] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [deviceName, setDeviceName] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg) return;
    if (open && !dlg.open) {
      setError(null);
      dlg.showModal();
    } else if (!open && dlg.open) {
      programmaticCloseRef.current = true;
      dlg.close();
    }
    return () => {
      if (dlg.open) {
        programmaticCloseRef.current = true;
        dlg.close();
      }
    };
  }, [open]);

  useEffect(() => {
    const dlg = dialogRef.current;
    if (!dlg) return;
    const onNativeClose = () => {
      if (programmaticCloseRef.current) {
        programmaticCloseRef.current = false;
        return;
      }
      onClose();
    };
    dlg.addEventListener("close", onNativeClose);
    const onBackdropClick = (event: MouseEvent) => {
      if ("closedBy" in HTMLDialogElement.prototype) return;
      if (event.target !== dlg) return;
      const rect = dlg.getBoundingClientRect();
      const inside =
        rect.top <= event.clientY &&
        event.clientY <= rect.top + rect.height &&
        rect.left <= event.clientX &&
        event.clientX <= rect.left + rect.width;
      if (!inside) dlg.close();
    };
    dlg.addEventListener("click", onBackdropClick);
    return () => {
      dlg.removeEventListener("close", onNativeClose);
      dlg.removeEventListener("click", onBackdropClick);
    };
  }, [onClose]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!endpointOrId.trim()) return;
    setSubmitting(true);
    setError(null);
    try {
      await onSubmit({
        provider,
        endpointOrId: endpointOrId.trim(),
        displayName: displayName.trim() || null,
        deviceName: deviceName.trim() || null,
        extraIpv4: [],
      });
      setEndpointOrId("");
      setDisplayName("");
      setDeviceName("");
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <dialog
      ref={dialogRef}
      className="dp-dialog"
      aria-labelledby={titleId}
      {...({ closedby: "any" } as Record<string, string>)}
    >
      <form onSubmit={handleSubmit} className="p-5 space-y-4">
        <div className="flex items-center justify-between">
          <h2 id={titleId} className="text-[15px] font-semibold m-0">
            {t.resolvers.drawerTitle}
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="dp-btn dp-btn-ghost w-7 h-7 p-0"
            aria-label={t.resolvers.cancel}
          >
            <X size={14} />
          </button>
        </div>

        <div className="space-y-3">
          <div>
            <label className="block text-[12px] font-medium mb-1 text-[var(--text-secondary)]">
              {t.resolvers.providerLabel}
            </label>
            <Select
              ariaLabel={t.resolvers.providerLabel}
              value={provider}
              options={[
                { value: "nextdns", label: "NextDNS (Profile ID)" },
                { value: "adguard-private", label: "AdGuard DNS Private (Device ID)" },
                { value: "controld-custom", label: "Control D Custom (Resolver ID)" },
                { value: "generic", label: "Custom HTTPS DoH URL" },
              ]}
              onChange={(nextProvider) => setProvider(nextProvider as PersonalProvider)}
            />
          </div>

          <div>
            <label className="block text-[12px] font-medium mb-1 text-[var(--text-secondary)]">
              {t.resolvers.endpointLabel}
            </label>
            <input
              required
              value={endpointOrId}
              onChange={(e) => setEndpointOrId(e.target.value)}
              placeholder={
                provider === "nextdns"
                  ? "a1b2c3"
                  : provider === "generic"
                    ? "https://dns.example.com/dns-query"
                    : "your-profile-id"
              }
              className="dp-input mono"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-[12px] font-medium mb-1 text-[var(--text-secondary)]">
                {t.resolvers.displayNameLabel}
              </label>
              <input
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder="Work Laptop DoH"
                className="dp-input"
              />
            </div>
            {provider === "nextdns" && (
              <div>
                <label className="block text-[12px] font-medium mb-1 text-[var(--text-secondary)]">
                  {t.resolvers.deviceNameLabel}
                </label>
                <input
                  value={deviceName}
                  onChange={(e) => setDeviceName(e.target.value)}
                  placeholder="win11-pc"
                  className="dp-input mono"
                />
              </div>
            )}
          </div>
        </div>

        {error && (
          <div
            style={{ backgroundColor: "var(--error-bg)", color: "var(--error)" }}
            className="text-[12px] px-3 py-2 rounded-[var(--control-radius)]"
          >
            {error}
          </div>
        )}

        <div className="flex justify-end gap-2 pt-1">
          <button type="button" onClick={onClose} className="dp-btn">
            {t.resolvers.cancel}
          </button>
          <button type="submit" disabled={submitting} className="dp-btn dp-btn-primary">
            {t.resolvers.saveCustom}
          </button>
        </div>
      </form>
    </dialog>
  );
};
