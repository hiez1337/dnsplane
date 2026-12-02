import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { CommandPalette } from "../components/CommandPalette";
import { MESSAGES } from "../i18n/messages";
import type { ResolverProfile } from "../types/ipc";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const SAMPLE_RESOLVERS: ResolverProfile[] = [
  {
    id: "cloudflare",
    name: "Cloudflare 1.1.1.1",
    provider: "Cloudflare",
    iconId: "cloudflare",
    category: "speed",
    ipv4: ["1.1.1.1"],
    ipv6: [],
    dohUrl: "https://cloudflare-dns.com/dns-query",
    requiresHttp2: false,
    dynamicBootstrap: false,
    trustTier: "clean-public",
    summaryEn: "Fast",
    summaryRu: "Быстрый",
    tags: [],
    builtin: true,
  },
];

describe("CommandPalette", () => {
  it("renders group headings, listbox/option ARIA roles, and runs item on ArrowDown + Enter in input", () => {
    const onClose = vi.fn();
    const onNavigate = vi.fn();
    const onApplyResolver = vi.fn();
    const onPanicReset = vi.fn();
    const onProbeAll = vi.fn();

    render(
      <CommandPalette
        open={true}
        onClose={onClose}
        t={MESSAGES.en}
        resolvers={SAMPLE_RESOLVERS}
        onNavigate={onNavigate}
        onApplyResolver={onApplyResolver}
        onPanicReset={onPanicReset}
        onProbeAll={onProbeAll}
      />,
    );

    expect(screen.getByText("Quick Actions")).toBeTruthy();
    expect(screen.getByText("Navigation")).toBeTruthy();
    expect(screen.getByText("Apply Resolver")).toBeTruthy();
    expect(screen.getByRole("listbox")).toBeTruthy();
    expect(screen.getAllByRole("option").length).toBeGreaterThanOrEqual(8);

    const input = screen.getByRole("combobox");
    // Item 0 is Probe All, Item 1 is Panic DHCP
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "Enter" });

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onPanicReset).toHaveBeenCalledTimes(1);
    expect(onProbeAll).not.toHaveBeenCalled();
  });

  it("does NOT trigger selected palette item when pressing Enter on the Close button", () => {
    const onClose = vi.fn();
    const onProbeAll = vi.fn();

    render(
      <CommandPalette
        open={true}
        onClose={onClose}
        t={MESSAGES.en}
        resolvers={SAMPLE_RESOLVERS}
        onNavigate={vi.fn()}
        onApplyResolver={vi.fn()}
        onPanicReset={vi.fn()}
        onProbeAll={onProbeAll}
      />,
    );

    const closeBtn = screen.getByRole("button", { name: "Close" });
    fireEvent.keyDown(closeBtn, { key: "Enter" });
    expect(onProbeAll).not.toHaveBeenCalled();
  });

  it("filters resolvers and invokes onClose when native dialog close fires", () => {
    const onClose = vi.fn();
    const onApplyResolver = vi.fn();

    const { container } = render(
      <CommandPalette
        open={true}
        onClose={onClose}
        t={MESSAGES.en}
        resolvers={SAMPLE_RESOLVERS}
        onNavigate={vi.fn()}
        onApplyResolver={onApplyResolver}
        onPanicReset={vi.fn()}
        onProbeAll={vi.fn()}
      />,
    );

    const input = screen.getByRole("combobox");
    fireEvent.change(input, { target: { value: "cloudflare" } });
    expect(screen.getByRole("option", { name: /Cloudflare 1\.1\.1\.1/i })).toBeTruthy();

    const dialog = container.querySelector("dialog");
    expect(dialog).not.toBeNull();
    if (dialog) {
      fireEvent(dialog, new Event("close"));
    }
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
