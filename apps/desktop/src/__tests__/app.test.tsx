import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, fireEvent, waitFor, within } from "@testing-library/react";
import { MESSAGES } from "../i18n/messages";
import { KNOWN_ICON_IDS, ProviderIcon } from "../components/ProviderIcon";
import { App } from "../App";
import { api } from "../lib/tauriApi";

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
      expect(within(main).getByText("E2E Диагностика и Аудит")).toBeTruthy();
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
      expect(within(main).getByText("Split-DNS Маршрутизация")).toBeTruthy();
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
      expect(within(main).getByText("E2E Диагностика и Аудит")).toBeTruthy();
    });

    const customInput = within(main).getByPlaceholderText(/Доп\. домены/i) as HTMLInputElement;
    fireEvent.change(customInput, { target: { value: "example.org, api.github.com" } });
    fireEvent.click(within(main).getByRole("button", { name: "Запустить E2E проверку" }));

    await waitFor(() => {
      expect(within(main).getByText("example.org")).toBeTruthy();
      expect(within(main).getByText("api.github.com")).toBeTruthy();
    });
  });
});
