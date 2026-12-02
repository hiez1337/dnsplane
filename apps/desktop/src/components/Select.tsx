import type React from "react";
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Check, ChevronDown } from "lucide-react";

interface SelectOption {
  value: string;
  label: string;
}

interface SelectProps {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  ariaLabel?: string;
  className?: string;
  disabled?: boolean;
  placeholder?: string;
}

interface MenuCoords {
  top?: number;
  bottom?: number;
  left: number;
  minWidth: number;
  maxWidth: number;
  maxHeight: number;
}

/**
 * Accessible in-DOM custom select using Top Layer (`popover="manual"`) when supported.
 * Avoids the Windows WebView2 frameless-window (`decorations: false`) native Win32 `<select>`
 * popup bug while remaining above `<dialog>` modals and viewport-aware.
 */
export const Select: React.FC<SelectProps> = ({
  value,
  options,
  onChange,
  ariaLabel,
  className = "",
  disabled = false,
  placeholder = "—",
}) => {
  const listboxId = useId();
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(-1);
  const [coords, setCoords] = useState<MenuCoords | null>(null);
  const typeaheadRef = useRef<{ buffer: string; timer: number | null }>({
    buffer: "",
    timer: null,
  });

  const selectedIndex = useMemo(
    () => options.findIndex((opt) => opt.value === value),
    [options, value],
  );
  const selectedOption = selectedIndex >= 0 ? (options[selectedIndex] ?? null) : null;

  const computeCoords = useCallback((): MenuCoords | null => {
    const trigger = triggerRef.current;
    if (!trigger) return null;
    const rect = trigger.getBoundingClientRect();
    const margin = 8;
    const gap = 4;
    const spaceBelow = Math.max(0, window.innerHeight - rect.bottom - margin - gap);
    const spaceAbove = Math.max(0, rect.top - margin - gap);
    const openUpward = spaceBelow < 180 && spaceAbove > spaceBelow;
    const availableHeight = openUpward ? spaceAbove : spaceBelow;
    const maxHeight = Math.max(120, Math.min(280, availableHeight || 240));
    const maxWidth = Math.max(rect.width, Math.min(380, window.innerWidth - margin * 2));
    const left = Math.max(
      margin,
      Math.min(rect.left, window.innerWidth - Math.max(rect.width, 180) - margin),
    );

    return openUpward
      ? {
          bottom: window.innerHeight - rect.top + gap,
          left,
          minWidth: rect.width,
          maxWidth,
          maxHeight,
        }
      : {
          top: rect.bottom + gap,
          left,
          minWidth: rect.width,
          maxWidth,
          maxHeight,
        };
  }, []);

  const closeMenu = useCallback((restoreFocus = false) => {
    setOpen(false);
    setActiveIndex(-1);
    if (restoreFocus) {
      triggerRef.current?.focus();
    }
  }, []);

  const openMenu = useCallback(
    (initialIdx?: number) => {
      if (disabled || options.length === 0) return;
      setCoords(computeCoords());
      setActiveIndex(
        typeof initialIdx === "number" ? initialIdx : selectedIndex >= 0 ? selectedIndex : 0,
      );
      setOpen(true);
    },
    [computeCoords, disabled, options.length, selectedIndex],
  );

  const selectOption = useCallback(
    (opt: SelectOption) => {
      if (opt.value !== value) {
        onChange(opt.value);
      }
      closeMenu(true);
    },
    [closeMenu, onChange, value],
  );

  // Promote menu to browser Top Layer via Popover API when available (works inside <dialog> too)
  useLayoutEffect(() => {
    if (!open) return;
    const menu = menuRef.current as
      | (HTMLDivElement & {
          showPopover?: () => void;
          hidePopover?: () => void;
        })
      | null;
    if (menu && typeof menu.showPopover === "function") {
      try {
        menu.showPopover();
      } catch {
        // Already open or unsupported in jsdom
      }
    }
    return () => {
      if (menu && typeof menu.hidePopover === "function") {
        try {
          menu.hidePopover();
        } catch {
          // Already closed
        }
      }
    };
  }, [open]);

  // Keep active option visible inside scrollable menu
  useEffect(() => {
    if (!open || activeIndex < 0) return;
    const menu = menuRef.current;
    const item = menu?.querySelector<HTMLElement>(`[data-option-index="${activeIndex}"]`);
    if (item && typeof item.scrollIntoView === "function") {
      item.scrollIntoView({ block: "nearest" });
    }
  }, [open, activeIndex]);

  // Dismiss on outside click, Escape, resize, or outer scroll
  useEffect(() => {
    if (!open) return;

    const onPointerDown = (e: PointerEvent | MouseEvent) => {
      const target = e.target as Node | null;
      if (!target) return;
      if (triggerRef.current?.contains(target) || menuRef.current?.contains(target)) {
        return;
      }
      closeMenu(false);
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closeMenu(true);
      }
    };

    const onScrollOrResize = (e: Event) => {
      if (e.type === "scroll" && menuRef.current?.contains(e.target as Node | null)) {
        return;
      }
      const next = computeCoords();
      if (!next) {
        closeMenu(false);
        return;
      }
      setCoords(next);
    };

    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("mousedown", onPointerDown, true);
    document.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("resize", onScrollOrResize);
    window.addEventListener("scroll", onScrollOrResize, true);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("mousedown", onPointerDown, true);
      document.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("resize", onScrollOrResize);
      window.removeEventListener("scroll", onScrollOrResize, true);
    };
  }, [open, closeMenu, computeCoords]);

  useEffect(() => {
    const ref = typeaheadRef.current;
    return () => {
      if (ref.timer !== null) window.clearTimeout(ref.timer);
    };
  }, []);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (disabled || options.length === 0) return;

    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (!open) {
        openMenu(selectedIndex >= 0 ? Math.min(options.length - 1, selectedIndex + 1) : 0);
      } else {
        setActiveIndex((prev) => (prev + 1) % options.length);
      }
      return;
    }

    if (e.key === "ArrowUp") {
      e.preventDefault();
      if (!open) {
        openMenu(selectedIndex >= 0 ? Math.max(0, selectedIndex - 1) : options.length - 1);
      } else {
        setActiveIndex((prev) => (prev <= 0 ? options.length - 1 : prev - 1));
      }
      return;
    }

    if (e.key === "Home") {
      e.preventDefault();
      if (!open) openMenu(0);
      else setActiveIndex(0);
      return;
    }

    if (e.key === "End") {
      e.preventDefault();
      if (!open) openMenu(options.length - 1);
      else setActiveIndex(options.length - 1);
      return;
    }

    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (!open) {
        openMenu();
      } else {
        const activeOpt = activeIndex >= 0 ? options[activeIndex] : undefined;
        if (activeOpt) {
          selectOption(activeOpt);
        }
      }
      return;
    }

    if (e.key === "Tab" && open) {
      closeMenu(false);
      return;
    }

    // Simple type-ahead jump
    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const ref = typeaheadRef.current;
      ref.buffer = (ref.buffer + e.key).toLowerCase();
      if (ref.timer !== null) window.clearTimeout(ref.timer);
      ref.timer = window.setTimeout(() => {
        ref.buffer = "";
      }, 500);
      const matchIdx = options.findIndex((opt) => opt.label.toLowerCase().startsWith(ref.buffer));
      const matched = matchIdx >= 0 ? options[matchIdx] : undefined;
      if (matched) {
        if (open) {
          setActiveIndex(matchIdx);
        } else if (matched.value !== value) {
          onChange(matched.value);
        }
      }
    }
  };

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        role="combobox"
        disabled={disabled}
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listboxId : undefined}
        aria-activedescendant={
          open && activeIndex >= 0 ? `${listboxId}-opt-${activeIndex}` : undefined
        }
        onClick={() => {
          if (open) closeMenu(false);
          else openMenu();
        }}
        onKeyDown={handleKeyDown}
        className={`dp-input dp-select-trigger ${className}`.trim()}
      >
        <span className="truncate">{selectedOption?.label ?? placeholder}</span>
        <ChevronDown
          size={14}
          className={`shrink-0 transition-transform duration-150 ${open ? "rotate-180" : ""}`}
          style={{ color: "var(--text-muted)" }}
        />
      </button>

      {open && (
        <div
          ref={menuRef}
          id={listboxId}
          role="listbox"
          aria-label={ariaLabel}
          {...({ popover: "manual" } as React.HTMLAttributes<HTMLDivElement>)}
          className="dp-select-menu scroller"
          style={
            coords
              ? {
                  top: coords.top !== undefined ? `${coords.top}px` : undefined,
                  bottom: coords.bottom !== undefined ? `${coords.bottom}px` : undefined,
                  left: `${coords.left}px`,
                  minWidth: `${coords.minWidth}px`,
                  maxWidth: `${coords.maxWidth}px`,
                  maxHeight: `${coords.maxHeight}px`,
                }
              : undefined
          }
        >
          {options.map((opt, idx) => {
            const isSelected = opt.value === value;
            const isActive = idx === activeIndex;
            return (
              <div
                key={opt.value}
                id={`${listboxId}-opt-${idx}`}
                role="option"
                aria-selected={isSelected}
                data-option-index={idx}
                data-active={isActive ? "true" : undefined}
                data-selected={isSelected ? "true" : undefined}
                onMouseEnter={() => setActiveIndex(idx)}
                onMouseDown={(e) => {
                  // Prevent trigger blur before selection runs
                  e.preventDefault();
                }}
                onClick={() => selectOption(opt)}
                className="dp-select-option"
              >
                <span className="truncate">{opt.label}</span>
                {isSelected && (
                  <Check size={13} className="shrink-0" style={{ color: "var(--accent)" }} />
                )}
              </div>
            );
          })}
        </div>
      )}
    </>
  );
};
