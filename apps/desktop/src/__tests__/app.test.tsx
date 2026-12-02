import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, fireEvent, waitFor, within } from "@testing-library/react";
import { MESSAGES } from "../i18n/messages";
import { KNOWN_ICON_IDS, ProviderIcon } from "../components/ProviderIcon";
import { ToastHost } from "../components/ToastHost";
import { App } from "../App";
import { api } from "../lib/tauriApi";
import { handleTitlebarPointerDown } from "../lib/windowDrag";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("DNSPlane Desktop Frontend", () => {
  it("keeps Russian and English translation trees structurally identical", () => {
    const ruKeys = Object.keys(MESSAGES.ru).sort();
    const enKeys = Object.keys(MESSAGES.en).sort();
    expect(ruKeys).toEqual(enKeys);
    for (const section of ruKeys) {
      const ruVal = (MESSAGES.ru as unknown as Record<string, unknown>)[section];
      const enVal = (MESSAGES.en as unknown as Record<string, unknown>)[section];
      if (typeof ruVal === "object" && ruVal !== null && typeof enVal === "object" && enVal !== null) {
        expect(Object.keys(ruVal).sort()).toEqual(Object.keys(enVal).sort());
      }
    }
  });

  it("renders offline SVG icons for every registered provider family", () => {
    for (const id of KNOWN_ICON_IDS) {
      const { container } = render(<ProviderIcon iconId={id} size={20} />);
      const svg = container.querySelector("svg");
      expect(svg).not.toBeNull();
    }
  });

  it("renders main shell, navigates to Resolvers, and filters catalog", async () => {
    render(<App />);
    const main = await waitFor(() => {
      expect(screen.getByText("DNSPlane")).toBeTruthy();
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
      return screen.getByRole("main");
    });

    fireEvent.click(screen.getByRole("button", { name: "Резолверы" }));
    await waitFor(() => {
      expect(within(main).getByText("Каталог резолверов")).toBeTruthy();
      expect(within(main).getByText("GeoHide AI DNS")).toBeTruthy();
    });

    const input = within(main).getByPlaceholderText(/Поиск по имени/i);
    fireEvent.change(input, { target: { value: "mullvad" } });
    expect(within(main).getByText("Mullvad DNS Unfiltered")).toBeTruthy();
    expect(within(main).queryByText("GeoHide AI DNS")).toBeNull();
  });

  it("switches interface language from Russian to English cleanly", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
    });

    const langBtn = screen.getByTitle("Switch language (RU / EN)");
    fireEvent.click(langBtn);
    await waitFor(() => {
      expect(screen.getByText("Network Overview")).toBeTruthy();
    });
    // Toggle back to Russian so subsequent tests start cleanly in default locale
    fireEvent.click(langBtn);
    await waitFor(() => {
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
    });
  });

  it("renders SVG icons inside topbar action buttons and formats Diagnostics verdicts cleanly", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
    });

    const refreshBtn = screen.getByRole("button", { name: "Обновить" });
    expect(refreshBtn.querySelector("svg")).not.toBeNull();

    const themeBtn = screen.getByRole("button", { name: /Switch to (light|dark) theme/i });
    expect(themeBtn.querySelector("svg")).not.toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Диагностика" }));
    const main = screen.getByRole("main");
    await waitFor(() => {
      expect(within(main).getByText("E2E-диагностика и аудит")).toBeTruthy();
    });
    fireEvent.click(within(main).getByRole("button", { name: "Запустить E2E проверку" }));
    await waitFor(() => {
      expect(within(main).getByText("geo-blocked (403)")).toBeTruthy();
    });
  });

  it("preserves trailing commas while editing Split-DNS domains and saves normalized rules", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: "Split-DNS" }));
    const main = screen.getByRole("main");
    await waitFor(() => {
      expect(within(main).getByText("Маршрутизация Split-DNS")).toBeTruthy();
    });

    const domainInputs = within(main).getAllByPlaceholderText(/gemini\.google\.com/i) as HTMLInputElement[];
    const firstInput = domainInputs[0];

    fireEvent.change(firstInput, { target: { value: "foo.com," } });
    expect(firstInput.value).toBe("foo.com,");

    fireEvent.change(firstInput, { target: { value: "foo.com, bar.com" } });
    expect(firstInput.value).toBe("foo.com, bar.com");

    const saveBtn = within(main).getByRole("button", { name: "Сохранить правила" });
    fireEvent.click(saveBtn);
    await waitFor(() => {
      expect(firstInput.value).toBe("foo.com, bar.com");
      expect((saveBtn as HTMLButtonElement).disabled).toBe(true);
    });
  });

  it("shows a reload failure and keeps the edited rule available for retry", async () => {
    vi.spyOn(api, "saveSplitRules").mockRejectedValueOnce("Rules saved. Proxy reload failed.");
    render(<App />);
    await screen.findByText("Сетевой статус");
    fireEvent.click(screen.getByRole("button", { name: "Split-DNS" }));
    const inputs = await screen.findAllByPlaceholderText(/gemini\.google\.com/i);
    fireEvent.change(inputs[0], { target: { value: "retry.example" } });
    const save = screen.getByRole("button", { name: "Сохранить правила" }) as HTMLButtonElement;
    fireEvent.click(save);
    await screen.findByText("Rules saved. Proxy reload failed.");
    expect(save.disabled).toBe(false);
    expect((inputs[0] as HTMLInputElement).value).toBe("retry.example");
  });

  it("forwards custom domains input from DiagnosticsView into E2E probe", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: "Диагностика" }));
    const main = screen.getByRole("main");
    await waitFor(() => {
      expect(within(main).getByText("E2E-диагностика и аудит")).toBeTruthy();
    });

    const customInput = within(main).getByPlaceholderText(/Доп\. домены/i) as HTMLInputElement;
    fireEvent.change(customInput, { target: { value: "example.org, api.github.com" } });
    fireEvent.click(within(main).getByRole("button", { name: "Запустить E2E проверку" }));

    await waitFor(() => {
      expect(within(main).getByText("example.org")).toBeTruthy();
      expect(within(main).getByText("api.github.com")).toBeTruthy();
    });
  });

  it("renders visual 4-stage E2E pipeline, detail traces, verdict guide, and localized captive portal status", async () => {
    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Диагностика" }));
    const main = screen.getByRole("main");

    // 4-stage visual explainer & no-OS-change badge visible before running probe
    expect(within(main).getByText("Не меняет DNS Windows")).toBeTruthy();
    expect(within(main).getByText("1. Прямой DoH")).toBeTruthy();
    expect(within(main).getByText("4. HTTPS HEAD /")).toBeTruthy();

    // Run E2E probe and check per-domain detail trace, API 404 hint, DoH node badge, and verdict guide
    fireEvent.click(within(main).getByRole("button", { name: "Запустить E2E проверку" }));
    await waitFor(() => {
      expect(within(main).getByText("TLS valid -> HTTP 404 via 37.221.93.128")).toBeTruthy();
      expect(within(main).getByText("Расшифровка вердиктов")).toBeTruthy();
      expect(within(main).getByText("узел 37.221.93.128")).toBeTruthy();
      expect(within(main).getAllByText("TLS валиден · ответ корня API").length).toBeGreaterThanOrEqual(2);
    });

    // Run captive portal check and confirm localized Russian status label
    fireEvent.click(within(main).getByRole("button", { name: "Проверить Captive Portal" }));
    await waitFor(() => {
      expect(within(main).getByText("Прямой интернет (NCSI OK)")).toBeTruthy();
    });
  });

  it("expands and collapses multi-IP resolver pools in ResolversView", async () => {
    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Резолверы" }));
    const main = screen.getByRole("main");
    await within(main).findByText("GeoHide AI DNS");

    const expandGeohide = within(main).getByRole("button", { name: "+5 IP" });
    expect(within(main).queryByText(/45\.13\.237\.213/)).toBeNull();
    fireEvent.click(expandGeohide);
    expect(within(main).getByText(/45\.13\.237\.213/)).toBeTruthy();

    const expandComss = within(main).getByRole("button", { name: "+1 IP" });
    expect(within(main).queryByText(/91\.107\.124\.176/)).toBeNull();
    fireEvent.click(expandComss);
    expect(within(main).getByText(/91\.107\.124\.176/)).toBeTruthy();
  });

  it("shows timeout/error summary badges, per-stage counters, DoH-unreachable badge, and deduplicates custom domains", async () => {
    const spy = vi.spyOn(api, "runE2eProbe").mockResolvedValueOnce({
      resolverId: "geohide",
      resolverName: "GeoHide AI DNS",
      dohUrl: "https://dns.geohide.ru/dns-query",
      dohServerIp: null,
      checkedAt: "2026-12-01T12:30:00Z",
      durationMs: 3100,
      okCount: 0,
      totalCount: 3,
      domains: [
        {
          domain: "a.example",
          verdict: "timeout",
          dnsMs: 22,
          tlsHttpsMs: null,
          httpStatus: null,
          resolvedIpv4: ["203.0.113.1", "203.0.113.2", "203.0.113.3"],
          resolvedIpv6: ["2001:db8::1"],
          dohServerIp: null,
          connectedIp: "203.0.113.1",
          detail: "operation timed out",
        },
        {
          domain: "b.example",
          verdict: "sinkholed",
          dnsMs: 14,
          tlsHttpsMs: null,
          httpStatus: null,
          resolvedIpv4: ["0.0.0.0"],
          resolvedIpv6: [],
          dohServerIp: null,
          connectedIp: null,
          detail: "Sinkhole or excluded IP returned",
        },
        {
          domain: "c.example",
          verdict: "dns-failed",
          dnsMs: null,
          tlsHttpsMs: null,
          httpStatus: null,
          resolvedIpv4: [],
          resolvedIpv6: [],
          dohServerIp: null,
          connectedIp: null,
          detail: "DoH request failed",
        },
      ],
    });

    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Диагностика" }));
    const main = screen.getByRole("main");

    // Duplicate custom domains should deduplicate case-insensitively
    const customInput = within(main).getByPlaceholderText(/Доп\. домены/i);
    fireEvent.change(customInput, { target: { value: "a.example, A.EXAMPLE, b.example, c.example" } });
    fireEvent.click(within(main).getByRole("button", { name: "Запустить E2E проверку" }));

    await waitFor(() => {
      expect(spy).toHaveBeenCalledWith("geohide", ["a.example", "b.example", "c.example"]);
      expect(within(main).getByText("1 таймаут")).toBeTruthy();
      expect(within(main).getByText("2 ошибки")).toBeTruthy();
      // Should NOT fabricate a "узел ..." badge when dohServerIp is null
      expect(within(main).queryByText(/^узел /)).toBeNull();
      // Per-stage counters in explainer cards: DNS passed on 2/3, IP passed on 1/3, TLS/HTTP 0/3
      expect(within(main).getByText("2/3")).toBeTruthy();
      expect(within(main).getByText("1/3")).toBeTruthy();
    });

    // Expand multi-IP row answer (+1 IP)
    const expandRow = within(main).getByRole("button", { name: "+1 IP" });
    expect(within(main).queryByText("203.0.113.3")).toBeNull();
    fireEvent.click(expandRow);
    expect(within(main).getByText("203.0.113.3")).toBeTruthy();
  });

  it("audits browsers and manages Secure DNS policy (Apply DoH, Follow OS DNS, Reset)", async () => {
    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Диагностика" }));
    const main = screen.getByRole("main");

    fireEvent.click(within(main).getByRole("button", { name: "Аудит браузеров" }));
    await waitFor(() => {
      expect(within(main).getByText("Yandex Browser")).toBeTruthy();
      expect(within(main).getByText("Политика: HKLM")).toBeTruthy();
      expect(within(main).getAllByText("Настройки браузера").length).toBe(2);
    });

    // Reset button is disabled for browsers with no active Windows policy (Chrome, Edge)
    const initialResetButtons = within(main).getAllByRole("button", {
      name: "Сбросить политику",
    }) as HTMLButtonElement[];
    expect(initialResetButtons[0].disabled).toBe(true);
    expect(initialResetButtons[2].disabled).toBe(false);

    // Open custom in-DOM dropdown for Browser DoH target, pick Comss.one DNS, and apply to Chrome
    const targetSelect = within(main).getByRole("combobox", { name: "DoH для браузера" });
    fireEvent.click(targetSelect);
    const browserListbox = within(main).getByRole("listbox", { name: "DoH для браузера" });
    fireEvent.click(within(browserListbox).getByRole("option", { name: "Comss.one DNS" }));
    expect(within(main).queryByRole("listbox", { name: "DoH для браузера" })).toBeNull();

    // Verify E2E resolver dropdown also opens & supports keyboard navigation (ArrowDown + Enter)
    const e2eSelect = within(main).getByRole("combobox", { name: "Резолвер для проверки" });
    fireEvent.keyDown(e2eSelect, { key: "ArrowDown" });
    expect(within(main).getByRole("listbox", { name: "Резолвер для проверки" })).toBeTruthy();
    fireEvent.keyDown(e2eSelect, { key: "Enter" });
    expect(e2eSelect.textContent).toContain("MagicDNS AI");

    const applyButtons = within(main).getAllByRole("button", { name: "Задать DoH" });
    fireEvent.click(applyButtons[0]);
    await waitFor(() => {
      expect(within(main).getByText("https://dns.comss.one/dns-query")).toBeTruthy();
      expect(
        (within(main).getAllByRole("button", { name: "Сбросить политику" })[0] as HTMLButtonElement)
          .disabled
      ).toBe(false);
    });

    // Set Chrome to follow Windows OS DNS
    const followButtons = within(main).getAllByRole("button", { name: "Как в Windows" });
    fireEvent.click(followButtons[0]);
    await waitFor(() => {
      expect(within(main).getAllByText("Использует системный DNS").length).toBeGreaterThanOrEqual(1);
    });

    // Reset both Chrome and Yandex Browser policies -> all Reset buttons disabled, no HKLM badges left
    const resetButtons = within(main).getAllByRole("button", { name: "Сбросить политику" });
    fireEvent.click(resetButtons[0]);
    await waitFor(() => {
      expect(
        (within(main).getAllByRole("button", { name: "Сбросить политику" })[0] as HTMLButtonElement)
          .disabled
      ).toBe(true);
    });
    fireEvent.click(within(main).getAllByRole("button", { name: "Сбросить политику" })[2]);
    await waitFor(() => {
      expect(within(main).queryByText("Политика: HKLM")).toBeNull();
      expect(within(main).getAllByText("Настройки браузера").length).toBe(3);
    });
  });

  it("toggles Settings switches, checks for GitHub updates, and handles ToastHost queue", async () => {
    const updateSpy = vi.spyOn(api, "checkAppUpdate").mockResolvedValueOnce({
      currentVersion: "1.1.4",
      latestVersion: "1.1.4",
      hasUpdate: false,
      releaseUrl: "https://github.com/hiez1337/dnsplane/releases/latest",
      publishedAt: null,
      notesExcerpt: null,
      releaseNotes: null,
      assetUrl: null,
      assetName: null,
      assetSize: null,
      checksumsUrl: null,
    });

    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Настройки" }));
    const main = screen.getByRole("main");

    // Verify Switch defaults to closeToTray=false and toggles aria-checked cleanly
    const traySwitch = within(main).getByRole("switch", {
      name: "Сворачивать в трей при закрытии окна",
    });
    expect(traySwitch.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(traySwitch);
    await waitFor(() => {
      expect(traySwitch.getAttribute("aria-checked")).toBe("true");
    });

    // Check for updates -> shows structured ReleaseNotes, GitHub link, and in-app update actions
    updateSpy.mockResolvedValueOnce({
      currentVersion: "1.1.4",
      latestVersion: "1.2.0",
      hasUpdate: true,
      releaseUrl: "https://github.com/hiez1337/dnsplane/releases/tag/v1.2.0",
      publishedAt: "2026-12-02T03:00:00Z",
      notesExcerpt: "Улучшенное автообновление",
      releaseNotes:
        "### Исправлено\n- **Автообновление**: проверка `SHA-256` и перезапуск\n- Чистое закрытие `WebView2`",
      assetUrl:
        "https://github.com/hiez1337/dnsplane/releases/download/v1.2.0/dnsplane-v1.2.0-windows-x64.zip",
      assetName: "dnsplane-v1.2.0-windows-x64.zip",
      assetSize: 6_500_000,
      checksumsUrl: "https://github.com/hiez1337/dnsplane/releases/download/v1.2.0/SHA256SUMS.txt",
    });
    const openSpy = vi.spyOn(api, "openReleaseUrl").mockResolvedValueOnce();
    const downloadSpy = vi.spyOn(api, "downloadAppUpdate").mockResolvedValueOnce({
      version: "1.2.0",
      sha256: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
      stagedDir: "updates/v1.2.0/staged",
      stagedExePath: "updates/v1.2.0/staged/dnsplane.exe",
      zipPath: "updates/v1.2.0/dnsplane-v1.2.0-windows-x64.zip",
    });
    const installSpy = vi.spyOn(api, "installDownloadedUpdate").mockResolvedValueOnce();

    fireEvent.click(within(main).getByRole("button", { name: "Проверить обновления" }));
    await waitFor(() => {
      expect(within(main).getByText("Вышла версия: v1.2.0")).toBeTruthy();
      expect(screen.getByText("NEW")).toBeTruthy();
      expect(within(main).getByText("Исправлено")).toBeTruthy();
      expect(within(main).getByText("Автообновление").tagName).toBe("STRONG");
      expect(within(main).getByText("SHA-256").tagName).toBe("CODE");
      expect(within(main).getByText("WebView2").tagName).toBe("CODE");
    });

    fireEvent.click(within(main).getByRole("button", { name: "GitHub" }));
    expect(openSpy).toHaveBeenCalledWith(
      "https://github.com/hiez1337/dnsplane/releases/tag/v1.2.0"
    );

    fireEvent.click(within(main).getByRole("button", { name: "Скачать обновление" }));
    await waitFor(() => {
      expect(downloadSpy).toHaveBeenCalledTimes(1);
      expect(within(main).getByRole("button", { name: "Перезапустить и обновить" })).toBeTruthy();
    });

    fireEvent.click(within(main).getByRole("button", { name: "Перезапустить и обновить" }));
    expect(installSpy).toHaveBeenCalledTimes(1);

    // Direct ToastHost stack & action/dismiss verification
    cleanup();
    const onDismiss = vi.fn();
    const onAction = vi.fn();
    render(
      <ToastHost
        dismissLabel="Закрыть"
        onDismiss={onDismiss}
        toasts={[
          { id: 1, kind: "ok", text: "Первый тост", createdAt: 1 },
          {
            id: 2,
            kind: "err",
            text: "Ошибка сети",
            action: { label: "Повторить", onClick: onAction },
            createdAt: 2,
          },
        ]}
      />
    );
    expect(screen.getByRole("status").textContent).toContain("Первый тост");
    expect(screen.getByRole("alert").textContent).toContain("Ошибка сети");
    fireEvent.click(screen.getByRole("button", { name: "Повторить" }));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onDismiss).toHaveBeenCalledWith(2);
    fireEvent.click(screen.getAllByRole("button", { name: "Закрыть" })[0]);
    expect(onDismiss).toHaveBeenCalledWith(1);
  });

  it("initiates window drag only while left mouse button is held past threshold", () => {
    const onStartDrag = vi.fn();
    const onToggleMaximize = vi.fn();

    render(
      <div
        data-testid="titlebar"
        onPointerDown={(e) =>
          handleTitlebarPointerDown(e, { onStartDrag, onToggleMaximize })
        }
      >
        <button type="button">Action</button>
      </div>
    );

    const bar = screen.getByTestId("titlebar");
    const firePtr = (
      target: Window | HTMLElement,
      type: "pointerdown" | "pointermove" | "pointerup",
      init: MouseEventInit = {}
    ) => {
      fireEvent(target, new MouseEvent(type, { bubbles: true, cancelable: true, ...init }));
    };

    // 1. Plain click without >=4px drag does NOT trigger drag
    firePtr(bar, "pointerdown", { button: 0, clientX: 100, clientY: 20, detail: 1 });
    firePtr(window, "pointermove", { buttons: 1, clientX: 102, clientY: 21 });
    firePtr(window, "pointerup");
    expect(onStartDrag).not.toHaveBeenCalled();

    // 2. Moving without held left button (buttons: 0) does NOT trigger drag
    firePtr(bar, "pointerdown", { button: 0, clientX: 100, clientY: 20, detail: 1 });
    firePtr(window, "pointermove", { buttons: 0, clientX: 120, clientY: 20 });
    expect(onStartDrag).not.toHaveBeenCalled();

    // 3. Clicking interactive child button inside titlebar does NOT trigger drag
    const btn = screen.getByRole("button", { name: "Action" });
    firePtr(btn, "pointerdown", { button: 0, clientX: 100, clientY: 20, detail: 1 });
    firePtr(window, "pointermove", { buttons: 1, clientX: 130, clientY: 20 });
    expect(onStartDrag).not.toHaveBeenCalled();
    firePtr(window, "pointerup");

    // 4. Holding left button and moving >=4px triggers drag once
    firePtr(bar, "pointerdown", { button: 0, clientX: 100, clientY: 20, detail: 1 });
    firePtr(window, "pointermove", { buttons: 1, clientX: 106, clientY: 20 });
    firePtr(window, "pointermove", { buttons: 1, clientX: 120, clientY: 20 });
    expect(onStartDrag).toHaveBeenCalledTimes(1);

    // 5. Double-click toggles maximize without starting drag
    firePtr(bar, "pointerdown", { button: 0, clientX: 100, clientY: 20, detail: 2 });
    expect(onToggleMaximize).toHaveBeenCalledTimes(1);
    expect(onStartDrag).toHaveBeenCalledTimes(1);
  });
});
