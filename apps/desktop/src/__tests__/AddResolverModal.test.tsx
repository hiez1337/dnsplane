import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AddResolverModal } from "../components/AddResolverModal";
import { MESSAGES } from "../i18n/messages";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("AddResolverModal", () => {
  it("associates form labels with inputs and submits trimmed personal DoH config", async () => {
    const onClose = vi.fn();
    const onSubmit = vi.fn().mockResolvedValue(undefined);

    render(<AddResolverModal open={true} onClose={onClose} onSubmit={onSubmit} t={MESSAGES.en} />);

    const endpointInput = screen.getByLabelText("Profile ID or HTTPS URL") as HTMLInputElement;
    const displayNameInput = screen.getByLabelText("Display Name (optional)") as HTMLInputElement;
    const deviceInput = screen.getByLabelText("Device Label (NextDNS)") as HTMLInputElement;

    fireEvent.change(endpointInput, { target: { value: "  abc123  " } });
    fireEvent.change(displayNameInput, { target: { value: "My NextDNS" } });
    fireEvent.change(deviceInput, { target: { value: "work-pc" } });

    fireEvent.click(screen.getByRole("button", { name: "Save Resolver" }));

    await waitFor(() => {
      expect(onSubmit).toHaveBeenCalledWith({
        provider: "nextdns",
        endpointOrId: "abc123",
        displayName: "My NextDNS",
        deviceName: "work-pc",
        extraIpv4: [],
      });
      expect(onClose).toHaveBeenCalledTimes(1);
    });
  });

  it("displays an alert when submission fails and keeps modal open", async () => {
    const onClose = vi.fn();
    const onSubmit = vi.fn().mockRejectedValue("Invalid NextDNS ID");

    render(<AddResolverModal open={true} onClose={onClose} onSubmit={onSubmit} t={MESSAGES.en} />);

    fireEvent.change(screen.getByLabelText("Profile ID or HTTPS URL"), {
      target: { value: "bad!" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save Resolver" }));

    await waitFor(() => {
      expect(screen.getByRole("alert").textContent).toContain("Invalid NextDNS ID");
    });
    expect(onClose).not.toHaveBeenCalled();
  });
});
