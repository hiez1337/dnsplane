import React, { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { ArrowRight, RotateCcw, Search, ShieldCheck, X } from "lucide-react";
import type { ResolverProfile } from "../types/ipc";
import type { Messages } from "../i18n/messages";
import type { NavTab } from "./Sidebar";
import { ProviderIcon } from "./ProviderIcon";
import { useModalDialog } from "../hooks/useModalDialog";

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  t: Messages;
  resolvers: ResolverProfile[];
  onNavigate: (tab: NavTab) => void;
  onApplyResolver: (id: string) => void;
  onPanicReset: () => void;
  onProbeAll: () => void;
}

type PaletteGroup = "actions" | "navigation" | "resolvers";

interface PaletteItem {
  id: string;
  group: PaletteGroup;
  label: string;
  sublabel?: string;
  icon?: React.ReactNode;
  run: () => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  onClose,
  t,
  resolvers,
  onNavigate,
  onApplyResolver,
  onPanicReset,
  onProbeAll,
}) => {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);
  const titleId = useId();
  const inputId = useId();
  const listboxId = useId();
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);

  const handleOpen = useCallback(() => {
    setQuery("");
    setSelectedIndex(0);
    requestAnimationFrame(() => inputRef.current?.focus());
  }, []);

  const dialogRef = useModalDialog({ open, onClose, onOpen: handleOpen });

  const items = useMemo<PaletteItem[]>(() => {
    const base: PaletteItem[] = [
      {
        id: "act-probe",
        group: "actions",
        label: t.resolvers.testAll,
        sublabel: t.commandPalette.probeSublabel,
        icon: <ShieldCheck size={14} />,
        run: () => {
          onNavigate("resolvers");
          onProbeAll();
        },
      },
      {
        id: "act-reset",
        group: "actions",
        label: t.topbar.panicReset,
        sublabel: t.commandPalette.resetSublabel,
        icon: <RotateCcw size={14} />,
        run: onPanicReset,
      },
      ...(
        [
          ["overview", t.nav.overview],
          ["resolvers", t.nav.resolvers],
          ["split-dns", t.nav.splitDns],
          ["diagnostics", t.nav.diagnostics],
          ["nrpt-backups", t.nav.nrptBackups],
          ["settings", t.nav.settings],
        ] as Array<[NavTab, string]>
      ).map(([tab, label]) => ({
        id: `nav-${tab}`,
        group: "navigation" as const,
        label,
        icon: <ArrowRight size={14} />,
        run: () => onNavigate(tab),
      })),
      ...resolvers.map((r) => ({
        id: `res-${r.id}`,
        group: "resolvers" as const,
        label: r.name,
        sublabel: `${r.provider} · ${r.ipv4[0] ?? ""}`,
        icon: <ProviderIcon iconId={r.iconId} size={16} />,
        run: () => onApplyResolver(r.id),
      })),
    ];

    const q = query.trim().toLowerCase();
    if (!q) return base.slice(0, 14);
    return base
      .filter(
        (item) =>
          item.label.toLowerCase().includes(q) ||
          (item.sublabel && item.sublabel.toLowerCase().includes(q)),
      )
      .slice(0, 18);
  }, [query, resolvers, t, onApplyResolver, onNavigate, onPanicReset, onProbeAll]);

  const groupLabels: Record<PaletteGroup, string> = {
    actions: t.commandPalette.groupActions,
    navigation: t.commandPalette.groupNavigation,
    resolvers: t.commandPalette.groupResolvers,
  };

  useEffect(() => {
    if (!open || items.length === 0) return;
    const activeEl = listRef.current?.querySelector<HTMLElement>(
      `[data-palette-index="${selectedIndex}"]`,
    );
    if (activeEl && typeof activeEl.scrollIntoView === "function") {
      activeEl.scrollIntoView({ block: "nearest" });
    }
  }, [open, selectedIndex, items.length]);

  const activeItem = items[selectedIndex];
  const activeOptionId = activeItem ? `${listboxId}-opt-${activeItem.id}` : undefined;

  const handleKeyDown = (e: React.KeyboardEvent) => {
    const target = e.target as Node | null;
    const inInputOrList =
      target === inputRef.current || Boolean(target && listRef.current?.contains(target));

    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIndex((i) => Math.min(i + 1, Math.max(items.length - 1, 0)));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIndex((i) => Math.max(i - 1, 0));
    } else if (e.key === "Enter" && inInputOrList && activeItem) {
      e.preventDefault();
      onClose();
      activeItem.run();
    }
  };

  return (
    <dialog
      ref={dialogRef}
      className="dp-dialog"
      aria-labelledby={titleId}
      {...({ closedby: "any" } as Record<string, string>)}
    >
      <div onKeyDown={handleKeyDown}>
        <div
          style={{ borderBottom: "1px solid var(--border-subtle)" }}
          className="flex items-center gap-2.5 px-3.5 h-12"
        >
          <Search size={15} style={{ color: "var(--text-muted)" }} />
          <label id={titleId} htmlFor={inputId} className="sr-only">
            {t.commandPalette.placeholder}
          </label>
          <input
            id={inputId}
            ref={inputRef}
            role="combobox"
            aria-expanded={open}
            aria-controls={listboxId}
            aria-activedescendant={activeOptionId}
            aria-autocomplete="list"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            placeholder={t.commandPalette.placeholder}
            className="flex-1 bg-transparent border-0 outline-none text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
          />
          <button
            type="button"
            onClick={onClose}
            className="dp-btn dp-btn-ghost w-7 h-7 p-0"
            aria-label={t.commandPalette.close}
          >
            <X size={14} />
          </button>
        </div>

        <div
          ref={listRef}
          id={listboxId}
          role="listbox"
          aria-labelledby={titleId}
          className="max-h-80 overflow-y-auto scroller p-2 space-y-1"
        >
          {items.length === 0 ? (
            <div style={{ color: "var(--text-muted)" }} className="py-8 text-center text-[13px]">
              {t.commandPalette.empty}
            </div>
          ) : (
            items.map((item, idx) => {
              const active = idx === selectedIndex;
              const prevGroup = idx > 0 ? items[idx - 1]?.group : null;
              const showGroupHeading = item.group !== prevGroup;
              return (
                <React.Fragment key={item.id}>
                  {showGroupHeading && (
                    <div
                      role="presentation"
                      style={{ color: "var(--text-muted)" }}
                      className="px-2.5 pt-2 pb-1 first:pt-1 text-[10.5px] font-semibold uppercase tracking-wider"
                    >
                      {groupLabels[item.group]}
                    </div>
                  )}
                  <button
                    id={`${listboxId}-opt-${item.id}`}
                    type="button"
                    role="option"
                    aria-selected={active}
                    data-palette-index={idx}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => {
                      onClose();
                      item.run();
                    }}
                    style={{
                      backgroundColor: active ? "var(--surface-hover)" : "transparent",
                      borderRadius: "var(--control-radius)",
                    }}
                    className="w-full flex items-center justify-between gap-3 px-2.5 h-9 border-0 cursor-pointer text-left text-[13px]"
                  >
                    <span className="flex items-center gap-2.5 min-w-0">
                      <span className="shrink-0" style={{ color: "var(--text-secondary)" }}>
                        {item.icon}
                      </span>
                      <span className="truncate font-medium text-[var(--text-primary)]">
                        {item.label}
                      </span>
                    </span>
                    {item.sublabel && (
                      <span
                        style={{ color: "var(--text-muted)" }}
                        className="mono text-[11px] truncate max-w-56"
                      >
                        {item.sublabel}
                      </span>
                    )}
                  </button>
                </React.Fragment>
              );
            })
          )}
        </div>
      </div>
    </dialog>
  );
};
