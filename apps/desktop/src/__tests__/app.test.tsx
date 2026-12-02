import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { ToastHost } from "../components/ToastHost";
import { App } from "../App";
import { api } from "../lib/tauriApi";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("DNSPlane Desktop App Integration", () => {
  it("renders main shell, navigates to Resolvers, shows SNI disclosure, and filters catalog", async () => {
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
      expect(within(main).getByText("Прозрачность AI Smart-DNS (SNI-прокси)")).toBeTruthy();
    });

    const input = within(main).getByPlaceholderText(/Поиск по имени/i);
    fireEvent.change(input, { target: { value: "mullvad" } });
    expect(within(main).getByText("Mullvad DNS Unfiltered")).toBeTruthy();
    expect(within(main).queryByText("GeoHide AI DNS")).toBeNull();
    // Filtered list has no SNI proxy resolvers -> disclosure hides
    expect(within(main).queryByText("Прозрачность AI Smart-DNS (SNI-прокси)")).toBeNull();
  });

  it("switches interface language between Russian and English and persists theme quick toggle", async () => {
    const saveSpy = vi.spyOn(api, "saveSettings");

    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
    });

    const langBtn = screen.getByTitle("Переключить язык (RU / EN)");
    fireEvent.click(langBtn);
    await waitFor(() => {
      expect(screen.getByText("Network Overview")).toBeTruthy();
    });

    const themeBtn = screen.getByRole("button", { name: /Switch to (light|dark) theme/i });
    fireEvent.click(themeBtn);
    await waitFor(() => {
      expect(saveSpy).toHaveBeenCalledWith(
        expect.objectContaining({ theme: expect.stringMatching(/^(dark|light|system)$/) }),
      );
    });

    // Toggle back to Russian so subsequent tests start cleanly in default locale
    fireEvent.click(screen.getByTitle("Switch language (RU / EN)"));
    await waitFor(() => {
      expect(screen.getByText("Сетевой статус")).toBeTruthy();
    });
  });

  it("renders SVG icons inside topbar buttons and runs Diagnostics E2E + Captive check", async () => {
    render(<App />);
    await screen.findByText("Сетевой статус");

    const refreshBtn = screen.getByRole("button", { name: "Обновить" });
    expect(refreshBtn.querySelector("svg")).not.toBeNull();

    const themeBtn = screen.getByRole("button", { name: /Включить (светлую|тёмную) тему/i });
    expect(themeBtn.querySelector("svg")).not.toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Диагностика" }));
    const main = screen.getByRole("main");
    await waitFor(() => {
      expect(within(main).getByText("E2E-диагностика и аудит")).toBeTruthy();
      expect(within(main).getByText("Не меняет DNS Windows")).toBeTruthy();
      expect(within(main).getByText("1. Прямой DoH")).toBeTruthy();
      expect(within(main).getByText("4. HTTPS HEAD /")).toBeTruthy();
    });

    fireEvent.click(within(main).getByRole("button", { name: "Запустить E2E проверку" }));
    await waitFor(() => {
      expect(within(main).getByText("geo-blocked (403)")).toBeTruthy();
      expect(within(main).getByText("TLS valid -> HTTP 404 via 37.221.93.128")).toBeTruthy();
      expect(within(main).getByText("Расшифровка вердиктов")).toBeTruthy();
      expect(within(main).getByText("узел 37.221.93.128")).toBeTruthy();
      expect(
        within(main).getAllByText("TLS валиден · ответ корня API").length,
      ).toBeGreaterThanOrEqual(2);
    });

    fireEvent.click(within(main).getByRole("button", { name: "Проверить Captive Portal" }));
    await waitFor(() => {
      expect(within(main).getByText("Прямой интернет (NCSI OK)")).toBeTruthy();
    });
  });

  it("preserves trailing commas in Split-DNS editor and retains edits on save failure", async () => {
    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Split-DNS" }));
    const main = screen.getByRole("main");
    await waitFor(() => {
      expect(within(main).getByText("Маршрутизация Split-DNS")).toBeTruthy();
    });

    const domainInputs = within(main).getAllByPlaceholderText(
      /gemini\.google\.com/i,
    ) as HTMLInputElement[];
    const firstInput = domainInputs[0]!;

    fireEvent.change(firstInput, { target: { value: "foo.com," } });
    expect(firstInput.value).toBe("foo.com,");

    fireEvent.change(firstInput, { target: { value: "foo.com, bar.com" } });
    const saveBtn = within(main).getByRole("button", {
      name: "Сохранить правила",
    }) as HTMLButtonElement;
    fireEvent.click(saveBtn);
    await waitFor(() => {
      expect(firstInput.value).toBe("foo.com, bar.com");
      expect(saveBtn.disabled).toBe(true);
    });

    // Reload failure keeps dirty state for retry
    vi.spyOn(api, "saveSplitRules").mockRejectedValueOnce("Rules saved. Proxy reload failed.");
    fireEvent.change(firstInput, { target: { value: "retry.example" } });
    fireEvent.click(saveBtn);
    await screen.findByText("Rules saved. Proxy reload failed.");
    expect(saveBtn.disabled).toBe(false);
    expect(firstInput.value).toBe("retry.example");
  });

  it("expands multi-IP resolver pools and deduplicates custom E2E domains", async () => {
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

    fireEvent.click(screen.getByRole("button", { name: "Резолверы" }));
    const main = screen.getByRole("main");
    await within(main).findByText("GeoHide AI DNS");

    const expandGeohide = within(main).getByRole("button", { name: "+5 IP" });
    expect(within(main).queryByText(/45\.13\.237\.213/)).toBeNull();
    fireEvent.click(expandGeohide);
    expect(within(main).getByText(/45\.13\.237\.213/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Диагностика" }));
    const customInput = within(main).getByPlaceholderText(/Доп\. домены/i);
    fireEvent.change(customInput, {
      target: { value: "a.example, A.EXAMPLE, b.example, c.example" },
    });
    fireEvent.click(within(main).getByRole("button", { name: "Запустить E2E проверку" }));

    await waitFor(() => {
      expect(spy).toHaveBeenCalledWith("geohide", ["a.example", "b.example", "c.example"]);
      expect(within(main).getByText("1 таймаут")).toBeTruthy();
      expect(within(main).getByText("2 ошибки")).toBeTruthy();
      expect(within(main).queryByText(/^узел /)).toBeNull();
    });

    const expandRow = within(main).getByRole("button", { name: "+1 IP" });
    expect(within(main).queryByText("203.0.113.3")).toBeNull();
    fireEvent.click(expandRow);
    expect(within(main).getByText("203.0.113.3")).toBeTruthy();
  });

  it("audits browsers and manages Secure DNS policy via custom Select dropdowns", async () => {
    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Диагностика" }));
    const main = screen.getByRole("main");

    fireEvent.click(within(main).getByRole("button", { name: "Аудит браузеров" }));
    await waitFor(() => {
      expect(within(main).getByText("Yandex Browser")).toBeTruthy();
      expect(within(main).getByText("Политика: HKLM")).toBeTruthy();
    });

    const targetSelect = within(main).getByRole("combobox", { name: "DoH для браузера" });
    fireEvent.click(targetSelect);
    const browserListbox = within(main).getByRole("listbox", { name: "DoH для браузера" });
    fireEvent.click(within(browserListbox).getByRole("option", { name: "Comss.one DNS" }));

    const e2eSelect = within(main).getByRole("combobox", { name: "Резолвер для проверки" });
    fireEvent.keyDown(e2eSelect, { key: "ArrowDown" });
    fireEvent.keyDown(e2eSelect, { key: "Enter" });
    expect(e2eSelect.textContent).toContain("MagicDNS AI");

    const applyButtons = within(main).getAllByRole("button", { name: "Задать DoH" });
    fireEvent.click(applyButtons[0]!);
    await waitFor(() => {
      expect(within(main).getByText("https://dns.comss.one/dns-query")).toBeTruthy();
    });

    const followButtons = within(main).getAllByRole("button", { name: "Как в Windows" });
    fireEvent.click(followButtons[0]!);
    await waitFor(() => {
      expect(within(main).getAllByText("Использует системный DNS").length).toBeGreaterThanOrEqual(
        1,
      );
    });

    fireEvent.click(within(main).getAllByRole("button", { name: "Сбросить политику" })[0]!);
    await waitFor(() => {
      expect(
        (within(main).getAllByRole("button", { name: "Сбросить политику" })[0] as HTMLButtonElement)
          .disabled,
      ).toBe(true);
    });
  });

  it("toggles Settings switches, checks/downloads/installs updates, and handles ToastHost", async () => {
    const updateSpy = vi.spyOn(api, "checkAppUpdate").mockResolvedValueOnce({
      currentVersion: "1.1.4",
      latestVersion: "1.1.4",
      hasUpdate: false,
      releaseUrl: "https://github.com/hiez1337/dnsplane/releases/latest",
    });

    render(<App />);
    await screen.findByText("Сетевой статус");

    fireEvent.click(screen.getByRole("button", { name: "Настройки" }));
    const main = screen.getByRole("main");

    const traySwitch = within(main).getByRole("switch", {
      name: "Сворачивать в трей при закрытии окна",
    });
    expect(traySwitch.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(traySwitch);
    await waitFor(() => {
      expect(traySwitch.getAttribute("aria-checked")).toBe("true");
    });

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
      expect(within(main).getByText("Автообновление").tagName).toBe("STRONG");
      expect(within(main).getByText("SHA-256").tagName).toBe("CODE");
    });

    fireEvent.click(within(main).getByRole("button", { name: "GitHub" }));
    expect(openSpy).toHaveBeenCalledWith(
      "https://github.com/hiez1337/dnsplane/releases/tag/v1.2.0",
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
      />,
    );
    expect(screen.getByRole("status").textContent).toContain("Первый тост");
    expect(screen.getByRole("alert").textContent).toContain("Ошибка сети");
    fireEvent.click(screen.getByRole("button", { name: "Повторить" }));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onDismiss).toHaveBeenCalledWith(2);
    fireEvent.click(screen.getAllByRole("button", { name: "Закрыть" })[0]!);
    expect(onDismiss).toHaveBeenCalledWith(1);
  });
});
