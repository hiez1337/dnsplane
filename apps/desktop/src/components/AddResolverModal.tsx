import type React from "react";
import { useCallback, useId, useState } from "react";
import { X } from "lucide-react";
import type { AddPersonalResolverInput, PersonalProvider } from "../types/ipc";
import type { Messages } from "../i18n/messages";
import { Select } from "./Select";
import { useModalDialog } from "../hooks/useModalDialog";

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
  const titleId = useId();
  const endpointId = useId();
  const displayNameId = useId();
  const deviceNameId = useId();
  const [provider, setProvider] = useState<PersonalProvider>("nextdns");
  const [endpointOrId, setEndpointOrId] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [deviceName, setDeviceName] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleOpen = useCallback(() => {
    setError(null);
  }, []);

  const dialogRef = useModalDialog({ open, onClose, onOpen: handleOpen });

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
            <span className="block text-[12px] font-medium mb-1 text-[var(--text-secondary)]">
              {t.resolvers.providerLabel}
            </span>
            <Select
              ariaLabel={t.resolvers.providerLabel}
              value={provider}
              options={[
                { value: "nextdns", label: t.resolvers.providerNextDns },
                { value: "adguard-private", label: t.resolvers.providerAdguard },
                { value: "controld-custom", label: t.resolvers.providerControlD },
                { value: "generic", label: t.resolvers.providerGeneric },
              ]}
              onChange={(nextProvider) => setProvider(nextProvider as PersonalProvider)}
            />
          </div>

          <div>
            <label
              htmlFor={endpointId}
              className="block text-[12px] font-medium mb-1 text-[var(--text-secondary)]"
            >
              {t.resolvers.endpointLabel}
            </label>
            <input
              id={endpointId}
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
              <label
                htmlFor={displayNameId}
                className="block text-[12px] font-medium mb-1 text-[var(--text-secondary)]"
              >
                {t.resolvers.displayNameLabel}
              </label>
              <input
                id={displayNameId}
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder={t.resolvers.displayNamePlaceholder}
                className="dp-input"
              />
            </div>
            {provider === "nextdns" && (
              <div>
                <label
                  htmlFor={deviceNameId}
                  className="block text-[12px] font-medium mb-1 text-[var(--text-secondary)]"
                >
                  {t.resolvers.deviceNameLabel}
                </label>
                <input
                  id={deviceNameId}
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
            role="alert"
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
