import { invoke } from "@tauri-apps/api/core";
import type {
  AddPersonalResolverInput,
  ApplyOutcome,
  AppSettings,
  AvailabilityMatrix,
  BackupSnapshot,
  BrowserDnsFinding,
  BrowserPolicyMode,
  CaptivePortalStatus,
  DeepProbeReport,
  FullStatusPayload,
  ProbeGoal,
  QueryLogPayload,
  ReleaseUpdateInfo,
  ResolverCatalog,
  ServiceInstallStatus,
  SplitDnsRule,
  StagedUpdateInfo,
  TargetMode,
  UserBundle,
} from "../types/ipc";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

// Rich offline preview dataset used only when rendered outside Tauri (browser preview / Vitest)
const MOCK_CATALOG: ResolverCatalog = {
  schemaVersion: 1,
  updatedAt: "2026-12-01",
  excludedIps: [],
  resolvers: [
    {
      id: "geohide",
      name: "GeoHide AI DNS",
      provider: "GeoHide",
      iconId: "geohide",
      category: "ai-access",
      ipv4: [
        "37.221.93.128",
        "37.221.93.141",
        "5.175.161.3",
        "31.25.239.132",
        "143.20.64.192",
        "5.175.161.40",
        "45.13.237.213",
      ],
      ipv6: [],
      dohUrl: "https://dns.geohide.ru/dns-query",
      dotHost: "dns.geohide.ru",
      requiresHttp2: false,
      dynamicBootstrap: true,
      trustTier: "third-party-sni-proxy",
      summaryEn: "Broad AI & Antigravity Smart-DNS (Gemini, AI Studio, ChatGPT) with rotating IPv4 pool",
      summaryRu: "Широкий AI Smart-DNS (Antigravity, Gemini, AI Studio, ChatGPT) с автообновлением IPv4",
      trustNoteEn: "Routes selected AI domains through a third-party SNI proxy.",
      trustNoteRu: "Направляет выбранные AI-домены через сторонний SNI-прокси.",
      tags: ["ai", "antigravity", "gemini", "chatgpt", "sni-proxy"],
      builtin: true,
    },
    {
      id: "magicdns",
      name: "MagicDNS AI",
      provider: "MagicDNS",
      iconId: "magicdns",
      category: "ai-access",
      ipv4: ["217.144.190.216", "109.120.187.249"],
      ipv6: [],
      dohUrl: "https://dns.magicdns.ru/dns-query",
      dotHost: "dns.magicdns.ru",
      requiresHttp2: false,
      dynamicBootstrap: true,
      trustTier: "third-party-sni-proxy",
      summaryEn: "RF Smart-DNS gateway for Gemini, ChatGPT, Claude and AI tools without full VPN",
      summaryRu: "RF Smart-DNS шлюз для Gemini, ChatGPT, Claude и AI-сервисов без VPN",
      trustNoteEn: "Routes selected AI domains through a third-party SNI proxy.",
      trustNoteRu: "Направляет выбранные AI-домены через сторонний SNI-прокси.",
      tags: ["ai", "gemini", "chatgpt", "claude", "sni-proxy"],
      builtin: true,
    },
    {
      id: "malw",
      name: "Malw Smart-DNS",
      provider: "Malw.link",
      iconId: "malw",
      category: "ai-access",
      ipv4: ["179.254.166.171", "164.5.224.81"],
      ipv6: [],
      dohUrl: "https://dns.malw.link/dns-query",
      dotHost: "dns.malw.link",
      requiresHttp2: true,
      dynamicBootstrap: true,
      trustTier: "third-party-sni-proxy",
      summaryEn: "Community Smart-DNS for Antigravity, Gemini, ChatGPT & Copilot (HTTP/2)",
      summaryRu: "Публичный Smart-DNS для Antigravity, Gemini, ChatGPT и Copilot (HTTP/2)",
      tags: ["ai", "antigravity", "gemini", "h2"],
      builtin: true,
    },
    {
      id: "comss",
      name: "Comss.one DNS",
      provider: "Comss.one",
      iconId: "comss",
      category: "ai-access",
      ipv4: ["45.8.146.108", "45.8.146.110", "91.107.124.176"],
      ipv6: [],
      dohUrl: "https://dns.comss.one/dns-query",
      dotHost: "dns.comss.one",
      requiresHttp2: false,
      dynamicBootstrap: true,
      trustTier: "third-party-sni-proxy",
      summaryEn: "Popular RF Smart-DNS + AdBlock (Gemini, AI Studio, ChatGPT) with dynamic IPs",
      summaryRu: "Популярный RF Smart-DNS + блокировка рекламы (Gemini, AI Studio, ChatGPT)",
      tags: ["ai", "gemini", "adblock"],
      builtin: true,
    },
    {
      id: "cloudflare",
      name: "Cloudflare 1.1.1.1",
      provider: "Cloudflare",
      iconId: "cloudflare",
      category: "speed",
      ipv4: ["1.1.1.1", "1.0.0.1"],
      ipv6: ["2606:4700:4700::1111", "2606:4700:4700::1001"],
      dohUrl: "https://cloudflare-dns.com/dns-query",
      dotHost: "one.one.one.one",
      requiresHttp2: false,
      dynamicBootstrap: false,
      trustTier: "clean-public",
      summaryEn: "Fastest global anycast unfiltered DoH/DoT with full IPv6 & DNSSEC",
      summaryRu: "Самый быстрый глобальный чистый DoH/DoT с полной поддержкой IPv6 и DNSSEC",
      tags: ["speed", "gaming", "ipv6", "no-logs"],
      builtin: true,
    },
    {
      id: "google",
      name: "Google Public DNS",
      provider: "Google",
      iconId: "google",
      category: "speed",
      ipv4: ["8.8.8.8", "8.8.4.4"],
      ipv6: ["2001:4860:4860::8888", "2001:4860:4860::8844"],
      dohUrl: "https://dns.google/dns-query",
      dotHost: "dns.google",
      requiresHttp2: false,
      dynamicBootstrap: false,
      trustTier: "clean-public",
      summaryEn: "Reference anycast resolver with optimal Google/OAuth/Cloud CDN routing",
      summaryRu: "Эталонный публичный DNS с оптимальной маршрутизацией Google/OAuth/Cloud",
      tags: ["speed", "ipv6", "dnssec"],
      builtin: true,
    },
    {
      id: "quad9",
      name: "Quad9 Secured",
      provider: "Quad9",
      iconId: "quad9",
      category: "privacy",
      ipv4: ["9.9.9.9", "149.112.112.112"],
      ipv6: ["2620:fe::fe", "2620:fe::9"],
      dohUrl: "https://dns.quad9.net/dns-query",
      dotHost: "dns.quad9.net",
      requiresHttp2: true,
      dynamicBootstrap: false,
      trustTier: "filtered-public",
      summaryEn: "Swiss privacy-first resolver with malware blocking & DNSSEC (HTTP/2)",
      summaryRu: "Швейцарский приватный DNS с защитой от угроз и DNSSEC (HTTP/2)",
      tags: ["privacy", "security", "ipv6", "no-logs"],
      builtin: true,
    },
    {
      id: "mullvad",
      name: "Mullvad DNS Unfiltered",
      provider: "Mullvad",
      iconId: "mullvad",
      category: "privacy",
      ipv4: ["194.242.2.2"],
      ipv6: ["2a07:e340::2"],
      dohUrl: "https://dns.mullvad.net/dns-query",
      dotHost: "dns.mullvad.net",
      requiresHttp2: true,
      dynamicBootstrap: false,
      trustTier: "clean-public",
      summaryEn: "Strict no-logs Swedish privacy DoH/DoT (RAM-only servers, HTTP/2)",
      summaryRu: "Строгий шведский приватный DoH/DoT без логов (RAM-серверы, HTTP/2)",
      tags: ["privacy", "no-logs", "ipv6"],
      builtin: true,
    },
    {
      id: "adguard-default",
      name: "AdGuard DNS (AdBlock)",
      provider: "AdGuard",
      iconId: "adguard",
      category: "adblock",
      ipv4: ["94.140.14.14", "94.140.15.15"],
      ipv6: ["2a10:50c0::ad1:ff", "2a10:50c0::ad2:ff"],
      dohUrl: "https://dns.adguard-dns.com/dns-query",
      dotHost: "dns.adguard-dns.com",
      requiresHttp2: false,
      dynamicBootstrap: false,
      trustTier: "filtered-public",
      summaryEn: "Blocks ads, trackers, and phishing domains across all Windows apps",
      summaryRu: "Блокирует рекламу, трекеры и фишинг на уровне всей системы",
      tags: ["adblock", "security", "ipv6"],
      builtin: true,
    },
    {
      id: "controld-p2",
      name: "Control D Ads & Trackers (p2)",
      provider: "Control D",
      iconId: "controld",
      category: "adblock",
      ipv4: ["76.76.2.2", "76.76.10.2"],
      ipv6: ["2606:1a40::2", "2606:1a40:1::2"],
      dohUrl: "https://freedns.controld.com/p2",
      dotHost: "p2.freedns.controld.com",
      requiresHttp2: false,
      dynamicBootstrap: false,
      trustTier: "filtered-public",
      summaryEn: "Fast Anycast malware, ad & tracker blocking with zero logs",
      summaryRu: "Быстрый Anycast DoH с блокировкой рекламы, трекеров и угроз",
      tags: ["adblock", "security", "ipv6"],
      builtin: true,
    },
    {
      id: "cloudflare-family",
      name: "Cloudflare Family (1.1.1.3)",
      provider: "Cloudflare",
      iconId: "cloudflare",
      category: "family",
      ipv4: ["1.1.1.3", "1.0.0.3"],
      ipv6: ["2606:4700:4700::1113", "2606:4700:4700::1003"],
      dohUrl: "https://family.cloudflare-dns.com/dns-query",
      dotHost: "family.cloudflare-dns.com",
      requiresHttp2: false,
      dynamicBootstrap: false,
      trustTier: "filtered-public",
      summaryEn: "Blocks malware and adult content with Cloudflare Anycast speed",
      summaryRu: "Блокировка вредоносных и взрослых сайтов на скорости Cloudflare",
      tags: ["family", "security", "ipv6"],
      builtin: true,
    },
    {
      id: "yandex-basic",
      name: "Yandex.DNS Basic",
      provider: "Yandex",
      iconId: "yandex",
      category: "domestic",
      ipv4: ["77.88.8.1", "77.88.8.8"],
      ipv6: ["2a02:6b8::feed:ff", "2a02:6b8:0:1::feed:ff"],
      dohUrl: "https://common.dot.dns.yandex.net/dns-query",
      dotHost: "common.dot.dns.yandex.net",
      requiresHttp2: true,
      dynamicBootstrap: false,
      trustTier: "clean-public",
      summaryEn: "Clean RF domestic DoH/DoT with ultra-low local ping (HTTP/2)",
      summaryRu: "Чистый РФ DoH/DoT с минимальным пингом и устойчивостью к ТСПУ (HTTP/2)",
      tags: ["domestic", "speed", "ipv6"],
      builtin: true,
    },
  ],
};

let mockSettings: AppSettings = {
  mode: "os-native-doh",
  theme: "dark",
  language: "ru",
  targetMode: "auto",
  activeResolverId: "cloudflare",
  defaultSplitUpstreamId: "cloudflare",
  fallbackSplitUpstreamIds: ["google", "yandex-basic"],
  encryptedOnlyDoh: true,
  enableIpv6Doh: true,
  bypassLanDomains: true,
  closeToTray: false,
  autoWatchNetwork: true,
  catalogUrl: "https://raw.githubusercontent.com/hiez1337/dnsplane/main/catalog/resolvers.v1.json",
  favoriteResolverIds: ["cloudflare", "geohide", "magicdns", "adguard-default"],
  settingsVersion: 2,
};

let mockRules: SplitDnsRule[] = [
  {
    id: "ai-google-antigravity",
    name: "Google AI & Antigravity",
    enabled: true,
    domains: ["antigravity.google", "cloudcode-pa.googleapis.com", "gemini.google.com", "aistudio.google.com"],
    primaryResolverId: "geohide",
    fallbackResolverIds: ["magicdns", "malw"],
    blockAaaa: true,
    stripHttpsSvcb: true,
    builtin: true,
  },
  {
    id: "ai-openai-anthropic",
    name: "OpenAI & Anthropic",
    enabled: true,
    domains: ["chatgpt.com", "openai.com", "claude.ai", "anthropic.com"],
    primaryResolverId: "magicdns",
    fallbackResolverIds: ["geohide", "comss"],
    blockAaaa: true,
    stripHttpsSvcb: true,
    builtin: true,
  },
  {
    id: "rf-domestic-clean",
    name: "RF Domestic & Banking (Direct Clean)",
    enabled: true,
    domains: ["gosuslugi.ru", "sberbank.ru", "tbank.ru", "yandex.ru"],
    primaryResolverId: "yandex-basic",
    fallbackResolverIds: ["cloudflare"],
    blockAaaa: false,
    stripHttpsSvcb: false,
    builtin: true,
  },
];

let mockStatus: FullStatusPayload = {
  network: {
    windows: {
      productName: "Windows 11 Pro",
      displayVersion: "24H2",
      buildNumber: 26100,
      supportsNativeDoh: true,
    },
    isElevated: false,
    vpn: { active: false, adapters: [], port53HijackLikely: false },
    ipv6Leak: {
      hasLeakRisk: false,
      exposedIpv6Dns: [],
      detailEn: "No unencrypted IPv6 DNS servers detected.",
      detailRu: "Незащищённых IPv6 DNS-серверов не обнаружено.",
    },
    adapters: [
      {
        interfaceGuid: "{11111111-2222-3333-4444-555555555555}",
        interfaceIndex: 12,
        name: "Ethernet",
        description: "Intel(R) Ethernet Controller I225-V",
        isVpn: false,
        ipv4Dhcp: false,
        ipv4Dns: ["1.1.1.1", "1.0.0.1"],
        ipv6Dhcp: false,
        ipv6Dns: ["2606:4700:4700::1111"],
        dohFlags: { "1.1.1.1": 9, "1.0.0.1": 9, "2606:4700:4700::1111": 9 },
      },
      {
        interfaceGuid: "{66666666-7777-8888-9999-aaaaaaaaaaaa}",
        interfaceIndex: 18,
        name: "Wi-Fi",
        description: "Intel(R) Wi-Fi 6E AX211 160MHz",
        isVpn: false,
        ipv4Dhcp: true,
        ipv4Dns: ["192.168.1.1"],
        ipv6Dhcp: true,
        ipv6Dns: [],
        dohFlags: {},
      },
    ],
    defaultGatewayIpv4: "192.168.1.1",
  },
  doh: {
    ipv4Templates: 2,
    ipv6Templates: 1,
    enterpriseDohPolicy: null,
    registeredIpv6Ips: ["2606:4700:4700::1111"],
    entries: [
      { serverIp: "1.1.1.1", template: "https://cloudflare-dns.com/dns-query", isIpv6: false },
      { serverIp: "1.0.0.1", template: "https://cloudflare-dns.com/dns-query", isIpv6: false },
      { serverIp: "2606:4700:4700::1111", template: "https://cloudflare-dns.com/dns-query", isIpv6: true },
    ],
  },
  nrpt: {
    totalRules: 0,
    flaggedCount: 0,
    cleanCount: 0,
    rules: [],
  },
  service: {
    installed: false,
    running: false,
    stateLabel: "Not Installed",
    pipeReachable: false,
  },
  proxyStats: null,
  settings: mockSettings,
  captivePaused: false,
};

let mockBrowsers: BrowserDnsFinding[] = [
  {
    browserId: "chrome",
    browser: "Google Chrome",
    mode: "automatic-secure",
    bypassesSystemDns: true,
    dohTemplate: null,
    policyScope: null,
    canManagePolicy: true,
    detailEn: "Automatic Secure DNS enabled — browser may auto-upgrade to its own DoH provider and bypass Split-DNS.",
    detailRu: "Включён авто-режим Secure DNS — браузер может самостоятельно переключаться на DoH в обход Split-DNS.",
  },
  {
    browserId: "edge",
    browser: "Microsoft Edge",
    mode: "custom-secure",
    bypassesSystemDns: true,
    dohTemplate: "https://dns.google/dns-query",
    policyScope: null,
    canManagePolicy: true,
    detailEn: "Custom browser DoH bypasses Windows DNS & Split-DNS",
    detailRu: "Свой DoH в браузере обходит системный DNS и Split-DNS",
  },
  {
    browserId: "yandex",
    browser: "Yandex Browser",
    mode: "policy-enforced",
    bypassesSystemDns: true,
    dohTemplate: "https://cloudflare-dns.com/dns-query{?dns}",
    policyScope: "HKLM",
    canManagePolicy: true,
    detailEn: "Managed by Windows policy (HKLM): Automatic Secure DNS (DnsOverHttpsMode=automatic).",
    detailRu: "Политика Windows (HKLM): авто-режим Secure DNS (DnsOverHttpsMode=automatic).",
  },
];

export const api = {
  getFullStatus: async (): Promise<FullStatusPayload> =>
    isTauriRuntime() ? invoke("get_full_status") : { ...mockStatus, settings: { ...mockSettings } },

  getCatalog: async (): Promise<ResolverCatalog> =>
    isTauriRuntime() ? invoke("get_catalog") : { ...MOCK_CATALOG },

  syncCatalog: async (): Promise<ResolverCatalog> =>
    isTauriRuntime() ? invoke("sync_catalog") : { ...MOCK_CATALOG },

  saveSettings: async (settings: AppSettings): Promise<AppSettings> => {
    if (isTauriRuntime()) return invoke("save_settings", { settings });
    mockSettings = { ...settings };
    return mockSettings;
  },

  addPersonalResolver: async (input: AddPersonalResolverInput): Promise<ResolverCatalog> => {
    if (isTauriRuntime()) return invoke("add_personal_resolver", { input });
    const id = `custom-${Date.now()}`;
    MOCK_CATALOG.resolvers = [
      ...MOCK_CATALOG.resolvers,
      {
        id,
        name: input.displayName || `Custom (${input.provider})`,
        provider: input.provider,
        iconId: input.provider === "nextdns" ? "nextdns" : input.provider === "adguard-private" ? "adguard" : "custom",
        category: "custom",
        ipv4: input.extraIpv4.length ? input.extraIpv4 : ["45.90.28.0"],
        ipv6: [],
        dohUrl: input.endpointOrId.startsWith("https://")
          ? input.endpointOrId
          : `https://dns.nextdns.io/${input.endpointOrId}`,
        dotHost: null,
        requiresHttp2: false,
        dynamicBootstrap: true,
        trustTier: "filtered-public",
        summaryEn: "Personal encrypted DoH endpoint",
        summaryRu: "Персональный зашифрованный DoH-профиль",
        tags: ["custom"],
        builtin: false,
      },
    ];
    return { ...MOCK_CATALOG };
  },

  deleteCustomResolver: async (resolverId: string): Promise<ResolverCatalog> => {
    if (isTauriRuntime()) return invoke("delete_custom_resolver", { resolverId });
    MOCK_CATALOG.resolvers = MOCK_CATALOG.resolvers.filter((r) => r.id !== resolverId);
    return { ...MOCK_CATALOG };
  },

  getSplitRules: async (): Promise<SplitDnsRule[]> =>
    isTauriRuntime() ? invoke("get_split_rules") : [...mockRules],

  saveSplitRules: async (rules: SplitDnsRule[]): Promise<SplitDnsRule[]> => {
    if (isTauriRuntime()) return invoke("save_split_rules", { rules });
    mockRules = [...rules];
    return [...mockRules];
  },

  runAvailabilityCheck: async (goal: ProbeGoal = "auto", timeoutSecs = 3): Promise<AvailabilityMatrix> => {
    if (isTauriRuntime()) return invoke("run_availability_check", { goal, timeoutSecs });
    return {
      checkedAt: new Date().toISOString(),
      durationMs: 420,
      vpnActive: false,
      goal,
      recommendedIds: ["cloudflare", "geohide", "magicdns"],
      results: MOCK_CATALOG.resolvers.map((r, i) => ({
        resolverId: r.id,
        status: "online",
        latencyMs: 14 + i * 7.5,
        httpVersion: r.requiresHttp2 ? "HTTP/2" : "HTTP/2",
        resolvedIps: ["142.250.74.14"],
        bootstrapIp: r.ipv4[0] ?? null,
        error: null,
      })),
    };
  },

  runE2eProbe: async (resolverId: string, domains?: string[]): Promise<DeepProbeReport> => {
    if (isTauriRuntime()) return invoke("run_e2e_probe", { resolverId, domains });
    const prof = MOCK_CATALOG.resolvers.find((r) => r.id === resolverId);
    if (domains && domains.length > 0) {
      const customResults = domains.map((domain, idx) => {
        const ip = prof?.ipv4[0] ?? "93.184.216.34";
        return {
          domain,
          verdict: "ok" as const,
          dnsMs: 18 + idx * 3,
          tlsHttpsMs: 85 + idx * 7,
          httpStatus: 200,
          resolvedIpv4: [ip],
          resolvedIpv6: [],
          dohServerIp: prof?.ipv4[0] ?? null,
          connectedIp: ip,
          detail: `TLS valid -> HTTP 200 via ${ip}`,
        };
      });
      return {
        resolverId,
        resolverName: prof?.name ?? resolverId,
        dohUrl: prof?.dohUrl ?? "",
        dohServerIp: prof?.ipv4[0] ?? null,
        checkedAt: new Date().toISOString(),
        durationMs: 240,
        okCount: customResults.length,
        totalCount: customResults.length,
        domains: customResults,
      };
    }
    const dohIp = prof?.ipv4[0] ?? "37.221.93.128";
    return {
      resolverId,
      resolverName: prof?.name ?? resolverId,
      dohUrl: prof?.dohUrl ?? "https://dns.geohide.ru/dns-query",
      dohServerIp: dohIp,
      checkedAt: new Date().toISOString(),
      durationMs: 680,
      okCount: 7,
      totalCount: 8,
      domains: [
        { domain: "antigravity.google", verdict: "ok", dnsMs: 24, tlsHttpsMs: 92, httpStatus: 200, resolvedIpv4: ["37.221.93.128"], resolvedIpv6: [], dohServerIp: dohIp, connectedIp: "37.221.93.128", detail: "TLS valid -> HTTP 200 via 37.221.93.128" },
        { domain: "cloudcode-pa.googleapis.com", verdict: "ok", dnsMs: 28, tlsHttpsMs: 108, httpStatus: 404, resolvedIpv4: ["37.221.93.128"], resolvedIpv6: [], dohServerIp: dohIp, connectedIp: "37.221.93.128", detail: "TLS valid -> HTTP 404 via 37.221.93.128" },
        { domain: "gemini.google.com", verdict: "ok", dnsMs: 22, tlsHttpsMs: 114, httpStatus: 200, resolvedIpv4: ["37.221.93.128"], resolvedIpv6: [], dohServerIp: dohIp, connectedIp: "37.221.93.128", detail: "TLS valid -> HTTP 200 via 37.221.93.128" },
        { domain: "aistudio.google.com", verdict: "ok", dnsMs: 25, tlsHttpsMs: 118, httpStatus: 200, resolvedIpv4: ["37.221.93.128"], resolvedIpv6: [], dohServerIp: dohIp, connectedIp: "37.221.93.128", detail: "TLS valid -> HTTP 200 via 37.221.93.128" },
        { domain: "chatgpt.com", verdict: "ok", dnsMs: 31, tlsHttpsMs: 134, httpStatus: 200, resolvedIpv4: ["104.18.32.47", "172.64.155.209"], resolvedIpv6: [], dohServerIp: dohIp, connectedIp: "104.18.32.47", detail: "TLS valid -> HTTP 200 via 104.18.32.47" },
        { domain: "api.openai.com", verdict: "ok", dnsMs: 29, tlsHttpsMs: 121, httpStatus: 401, resolvedIpv4: ["172.66.0.243", "162.159.140.245"], resolvedIpv6: [], dohServerIp: dohIp, connectedIp: "172.66.0.243", detail: "TLS valid -> HTTP 401 via 172.66.0.243" },
        { domain: "claude.ai", verdict: "geo-blocked403", dnsMs: 35, tlsHttpsMs: 141, httpStatus: 403, resolvedIpv4: ["160.79.104.10"], resolvedIpv6: [], dohServerIp: dohIp, connectedIp: "160.79.104.10", detail: "TLS valid -> HTTP 403 via 160.79.104.10" },
        { domain: "github.com", verdict: "ok", dnsMs: 19, tlsHttpsMs: 84, httpStatus: 200, resolvedIpv4: ["140.82.121.4"], resolvedIpv6: [], dohServerIp: dohIp, connectedIp: "140.82.121.4", detail: "TLS valid -> HTTP 200 via 140.82.121.4" },
      ],
    };
  },

  runBrowserAudit: async (): Promise<BrowserDnsFinding[]> => {
    if (isTauriRuntime()) return invoke("run_browser_audit");
    return mockBrowsers.map((b) => ({ ...b }));
  },

  setBrowserDnsPolicy: async (
    browserId: string,
    mode: BrowserPolicyMode,
    opts?: { resolverId?: string; dohUrl?: string }
  ): Promise<BrowserDnsFinding[]> => {
    if (isTauriRuntime()) {
      return invoke("set_browser_dns_policy", {
        browserId,
        mode,
        resolverId: opts?.resolverId ?? null,
        dohUrl: opts?.dohUrl ?? null,
      });
    }
    const prof = opts?.resolverId
      ? MOCK_CATALOG.resolvers.find((r) => r.id === opts.resolverId)
      : undefined;
    const targetUrl = opts?.dohUrl ?? prof?.dohUrl ?? "https://cloudflare-dns.com/dns-query";
    mockBrowsers = mockBrowsers.map((b) => {
      if (b.browserId !== browserId) return b;
      const scope = "HKLM";
      if (mode === "apply-doh") {
        return {
          ...b,
          mode: "policy-enforced",
          bypassesSystemDns: true,
          dohTemplate: targetUrl,
          policyScope: scope,
          detailEn: `Managed by Windows policy (${scope}): forced Secure DNS (${targetUrl}).`,
          detailRu: `Политика Windows (${scope}): принудительный Secure DNS (${targetUrl}).`,
        };
      }
      if (mode === "follow-system-dns") {
        return {
          ...b,
          mode: "policy-enforced",
          bypassesSystemDns: false,
          dohTemplate: null,
          policyScope: scope,
          detailEn: `Managed by Windows policy (${scope}): Secure DNS is OFF — follows Windows DNS / Split-DNS.`,
          detailRu: `Политика Windows (${scope}): Secure DNS выключен — браузер использует системный DNS / Split-DNS.`,
        };
      }
      return {
        ...b,
        mode: "system-default",
        bypassesSystemDns: false,
        dohTemplate: null,
        policyScope: null,
        detailEn: "Uses system DNS settings.",
        detailRu: "Использует системные настройки DNS.",
      };
    });
    return mockBrowsers.map((b) => ({ ...b }));
  },

  runCaptivePortalCheck: async (): Promise<CaptivePortalStatus> => {
    if (isTauriRuntime()) return invoke("run_captive_portal_check");
    return {
      detected: false,
      online: true,
      redirectUrl: null,
      detail: "Microsoft NCSI connecttest succeeded (direct internet).",
    };
  },

  applyResolver: async (
    resolverId: string,
    opts?: { targetMode?: TargetMode; cleanNrpt?: boolean; dryRun?: boolean }
  ): Promise<ApplyOutcome> => {
    if (isTauriRuntime()) {
      return invoke("apply_resolver", {
        resolverId,
        targetMode: opts?.targetMode ?? null,
        cleanNrpt: opts?.cleanNrpt ?? false,
        dryRun: opts?.dryRun ?? false,
      });
    }
    const prof = MOCK_CATALOG.resolvers.find((r) => r.id === resolverId);
    if (!opts?.dryRun && prof) {
      mockSettings = { ...mockSettings, activeResolverId: prof.id };
      mockStatus.network.adapters[0].ipv4Dns = [...prof.ipv4];
      mockStatus.network.adapters[0].ipv6Dns = [...prof.ipv6];
    }
    return {
      success: true,
      dryRun: Boolean(opts?.dryRun),
      backupId: opts?.dryRun ? null : "20261201-120000-pre-apply",
      nrptCleaned: 0,
      actions: [
        {
          adapterName: "Ethernet",
          interfaceGuid: "{11111111-2222-3333-4444-555555555555}",
          isVpn: false,
          previousIpv4: ["1.1.1.1", "1.0.0.1"],
          targetIpv4: prof?.ipv4 ?? [],
          targetIpv6: prof?.ipv6 ?? [],
          dohTemplate: prof?.dohUrl ?? null,
          dohFlags: mockSettings.encryptedOnlyDoh ? 9 : 1,
        },
      ],
      warnings: [],
      error: null,
    };
  },

  panicReset: async (dryRun = false): Promise<ApplyOutcome> => {
    if (isTauriRuntime()) return invoke("panic_reset", { dryRun });
    if (!dryRun) mockSettings = { ...mockSettings, activeResolverId: null };
    return {
      success: true,
      dryRun,
      backupId: dryRun ? null : "20261201-120500-panic-reset",
      nrptCleaned: 0,
      actions: [],
      warnings: [],
      error: null,
    };
  },

  pauseForCaptivePortal: async (minutes = 5): Promise<ApplyOutcome> => {
    if (isTauriRuntime()) return invoke("pause_for_captive_portal", { minutes });
    mockStatus = { ...mockStatus, captivePaused: true };
    return { success: true, dryRun: false, backupId: "captive-pause", nrptCleaned: 0, actions: [], warnings: [], error: null };
  },

  resumeFromCaptivePause: async (): Promise<ApplyOutcome> => {
    if (isTauriRuntime()) return invoke("resume_from_captive_pause");
    mockStatus = { ...mockStatus, captivePaused: false };
    return { success: true, dryRun: false, backupId: "captive-pause", nrptCleaned: 0, actions: [], warnings: [], error: null };
  },

  startSplitDnsProxy: async () =>
    isTauriRuntime()
      ? invoke("start_split_dns_proxy")
      : {
          running: true,
          listenAddr: "127.0.0.53:53",
          totalQueries: 142,
          cacheHits: 64,
          cacheEntries: 88,
          ruleMatches: 39,
          suppressedAaaaOrQuic: 14,
          failovers: 0,
          errors: 0,
        },

  stopSplitDnsProxy: async (): Promise<boolean> =>
    isTauriRuntime() ? invoke("stop_split_dns_proxy") : true,

  getQueryLog: async (limit = 200): Promise<QueryLogPayload> => {
    if (isTauriRuntime()) return invoke("get_query_log", { limit });
    return {
      paused: false,
      events: [
        { seq: 104, timestamp: new Date().toISOString(), domain: "gemini.google.com", qtype: 1, action: "rule-routed", ruleName: "Google AI & Antigravity", upstreamId: "geohide", latencyMs: 23.4, ok: true },
        { seq: 103, timestamp: new Date().toISOString(), domain: "gemini.google.com", qtype: 28, action: "suppressed-aaaa", ruleName: "Google AI & Antigravity", upstreamId: "local", latencyMs: 0.1, ok: true },
        { seq: 102, timestamp: new Date().toISOString(), domain: "github.com", qtype: 1, action: "cache-hit", ruleName: null, upstreamId: "cloudflare", latencyMs: 0.2, ok: true },
        { seq: 101, timestamp: new Date().toISOString(), domain: "router.local", qtype: 1, action: "lan-bypass", ruleName: null, upstreamId: "lan-dhcp", latencyMs: 1.8, ok: true },
      ],
    };
  },

  setQueryLogPaused: async (paused: boolean): Promise<void> => {
    if (isTauriRuntime()) return invoke("set_query_log_paused", { paused });
  },

  clearQueryLog: async (): Promise<void> => {
    if (isTauriRuntime()) return invoke("clear_query_log");
  },

  cleanNrpt: async (): Promise<number> =>
    isTauriRuntime() ? invoke("clean_nrpt") : 0,

  listBackups: async (): Promise<BackupSnapshot[]> => {
    if (isTauriRuntime()) return invoke("list_backups");
    return [
      {
        id: "20261201-114500-pre-apply",
        label: "pre-apply-cloudflare",
        createdAt: new Date(Date.now() - 3600_000).toISOString(),
        adapters: mockStatus.network.adapters,
        nrptRules: [],
      },
    ];
  },

  restoreBackup: async (backupId: string, restoreNrpt = false): Promise<ApplyOutcome> => {
    if (isTauriRuntime()) return invoke("restore_backup", { backupId, restoreNrpt });
    return { success: true, dryRun: false, backupId, nrptCleaned: 0, actions: [], warnings: [], error: null };
  },

  installBackgroundService: async (): Promise<ServiceInstallStatus> =>
    isTauriRuntime()
      ? invoke("install_background_service")
      : { installed: true, running: true, stateLabel: "Running", pipeReachable: true },

  uninstallBackgroundService: async (): Promise<ServiceInstallStatus> =>
    isTauriRuntime()
      ? invoke("uninstall_background_service")
      : { installed: false, running: false, stateLabel: "Not Installed", pipeReachable: false },

  exportUserConfig: async (): Promise<UserBundle> => {
    if (isTauriRuntime()) return invoke("export_user_config");
    return { schemaVersion: 1, settings: mockSettings, customResolvers: [], splitRules: mockRules };
  },

  importUserConfig: async (bundle: UserBundle): Promise<void> => {
    if (isTauriRuntime()) return invoke("import_user_config", { bundle });
    mockSettings = { ...bundle.settings };
    mockRules = [...bundle.splitRules];
  },

  checkAppUpdate: async (): Promise<ReleaseUpdateInfo> => {
    if (isTauriRuntime()) return invoke("check_app_update");
    return {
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
    };
  },

  downloadAppUpdate: async (): Promise<StagedUpdateInfo> => {
    if (isTauriRuntime()) return invoke("download_app_update");
    return {
      version: "1.1.4",
      sha256: "0000000000000000000000000000000000000000000000000000000000000000",
      stagedDir: "updates/v1.1.4/staged",
      stagedExePath: "updates/v1.1.4/staged/dnsplane.exe",
      zipPath: "updates/v1.1.4/dnsplane-v1.1.4-windows-x64.zip",
    };
  },

  installDownloadedUpdate: async (): Promise<void> => {
    if (isTauriRuntime()) return invoke("install_downloaded_update");
  },

  openReleaseUrl: async (url: string): Promise<void> => {
    if (isTauriRuntime()) return invoke("open_release_url", { url });
    window.open(url, "_blank", "noopener,noreferrer");
  },

  startWindowDrag: async (): Promise<void> => {
    if (isTauriRuntime()) return invoke("start_window_drag");
  },
};
