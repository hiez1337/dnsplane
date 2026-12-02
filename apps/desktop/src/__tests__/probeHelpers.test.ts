import { describe, expect, it } from "vitest";
import {
  computeReportStats,
  formatVerdict,
  getPipelineStages,
  parseCustomDomains,
} from "../views/diagnostics/probeHelpers";

describe("probeHelpers", () => {
  it("parses, strips URL/path/port/trailing dots, and deduplicates domains case-insensitively", () => {
    const parsed = parseCustomDomains(
      "https://Gemini.Google.com/app, gemini.google.com., api.openai.com:443/v1  chatgpt.com  CHATGPT.COM",
    );
    expect(parsed).toEqual(["gemini.google.com", "api.openai.com", "chatgpt.com"]);
  });

  it("maps domain verdicts to accurate 4-stage pipeline states", () => {
    expect(getPipelineStages("ok")).toEqual({
      dns: "pass",
      ip: "pass",
      tls: "pass",
      http: "pass",
    });
    expect(getPipelineStages("geo-blocked403")).toEqual({
      dns: "pass",
      ip: "pass",
      tls: "pass",
      http: "warn",
    });
    expect(getPipelineStages("sinkholed")).toEqual({
      dns: "pass",
      ip: "fail",
      tls: "skip",
      http: "skip",
    });
    expect(getPipelineStages("tls-reset")).toEqual({
      dns: "pass",
      ip: "pass",
      tls: "fail",
      http: "skip",
    });
    expect(getPipelineStages("dns-failed")).toEqual({
      dns: "fail",
      ip: "skip",
      tls: "skip",
      http: "skip",
    });
  });

  it("computes aggregate report stats and formats verdicts", () => {
    const stats = computeReportStats({
      resolverId: "geohide",
      resolverName: "GeoHide",
      checkedAt: "2026-12-01T00:00:00Z",
      durationMs: 500,
      okCount: 1,
      totalCount: 4,
      domains: [
        {
          domain: "a.test",
          verdict: "ok",
          dnsMs: 10,
          tlsHttpsMs: 50,
          httpStatus: 200,
          resolvedIpv4: ["1.1.1.1"],
          resolvedIpv6: [],
          detail: null,
        },
        {
          domain: "b.test",
          verdict: "geo-blocked403",
          dnsMs: 10,
          tlsHttpsMs: 50,
          httpStatus: 403,
          resolvedIpv4: ["1.1.1.1"],
          resolvedIpv6: [],
          detail: null,
        },
        {
          domain: "c.test",
          verdict: "timeout",
          dnsMs: 10,
          tlsHttpsMs: null,
          httpStatus: null,
          resolvedIpv4: ["1.1.1.1"],
          resolvedIpv6: [],
          detail: null,
        },
        {
          domain: "d.test",
          verdict: "dns-failed",
          dnsMs: null,
          tlsHttpsMs: null,
          httpStatus: null,
          resolvedIpv4: [],
          resolvedIpv6: [],
          detail: null,
        },
      ],
    });
    expect(stats).toEqual({
      ok: 1,
      warn: 2,
      fail: 1,
      geoBlocked: 1,
      timeouts: 1,
      count: 4,
      total: 4,
      stagePass: { dns: 3, ip: 3, tls: 2, http: 1 },
    });
    expect(formatVerdict("geo-blocked403")).toBe("geo-blocked (403)");
    expect(formatVerdict("tls-reset")).toBe("TLS reset");
    expect(formatVerdict("dns-failed")).toBe("DNS failed");
  });
});
