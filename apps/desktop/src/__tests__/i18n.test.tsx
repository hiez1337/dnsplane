import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render } from "@testing-library/react";
import { MESSAGES } from "../i18n/messages";
import { KNOWN_ICON_IDS, ProviderIcon } from "../components/ProviderIcon";

afterEach(() => {
  cleanup();
});

describe("i18n & ProviderIcon", () => {
  it("keeps Russian and English translation trees structurally identical with non-empty strings", () => {
    const ruKeys = Object.keys(MESSAGES.ru).sort();
    const enKeys = Object.keys(MESSAGES.en).sort();
    expect(ruKeys).toEqual(enKeys);

    for (const section of ruKeys) {
      const ruVal = (MESSAGES.ru as unknown as Record<string, unknown>)[section];
      const enVal = (MESSAGES.en as unknown as Record<string, unknown>)[section];
      expect(typeof ruVal).toBe("object");
      expect(typeof enVal).toBe("object");
      if (
        typeof ruVal === "object" &&
        ruVal !== null &&
        typeof enVal === "object" &&
        enVal !== null
      ) {
        const ruSub = Object.keys(ruVal).sort();
        const enSub = Object.keys(enVal).sort();
        expect(ruSub).toEqual(enSub);
        for (const key of ruSub) {
          const rStr = (ruVal as Record<string, unknown>)[key];
          const eStr = (enVal as Record<string, unknown>)[key];
          expect(typeof rStr).toBe("string");
          expect(typeof eStr).toBe("string");
          expect((rStr as string).trim().length).toBeGreaterThan(0);
          expect((eStr as string).trim().length).toBeGreaterThan(0);
        }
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
});
