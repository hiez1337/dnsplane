export type ResolverCategory =
  | "ai-access"
  | "speed"
  | "privacy"
  | "adblock"
  | "family"
  | "domestic"
  | "custom";

export type TrustTier =
  | "clean-public"
  | "filtered-public"
  | "third-party-sni-proxy";

export type AppMode = "os-native-doh" | "local-split-proxy";
export type ThemeMode = "dark" | "light" | "system";
export type Language = "ru" | "en";
export type TargetMode = "auto" | "vpn" | "physical" | "both";
export type ProbeGoal = "auto" | "ai-access" | "speed" | "privacy" | "adblock";
export type ResolverStatus = "online" | "degraded" | "offline";
export type PersonalProvider = "nextdns" | "adguard-private" | "controld-custom" | "generic";

export interface ResolverProfile {
  id: string;
  name: string;
  provider: string;
  iconId: string;
  category: ResolverCategory;
  ipv4: string[];
  ipv6: string[];
  dohUrl: string;
  dotHost?: string | null;
  requiresHttp2: boolean;
  dynamicBootstrap: boolean;
  trustTier: TrustTier;
  summaryEn: string;
  summaryRu: string;
  trustNoteEn?: string | null;
  trustNoteRu?: string | null;
  tags: string[];
  builtin: boolean;
}

export interface ExcludedIpEntry {
  ip: string;
  label: string;
  reasonEn: string;
  reasonRu: string;
}

export interface ResolverCatalog {
  schemaVersion: number;
  updatedAt: string;
  resolvers: ResolverProfile[];
  excludedIps: ExcludedIpEntry[];
}

export interface SplitDnsRule {
  id: string;
  name: string;
  enabled: boolean;
  domains: string[];
  primaryResolverId: string;
  fallbackResolverIds: string[];
  blockAaaa: boolean;
  stripHttpsSvcb: boolean;
  builtin: boolean;
}

export interface WindowBounds {
  width: number;
  height: number;
  x?: number | null;
  y?: number | null;
  maximized: boolean;
}

export interface ReleaseUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
  publishedAt?: string | null;
  notesExcerpt?: string | null;
  releaseNotes?: string | null;
  assetUrl?: string | null;
  assetName?: string | null;
  assetSize?: number | null;
  checksumsUrl?: string | null;
}

export type UpdateProgressStatus =
  | "downloading"
  | "verifying"
  | "extracting"
  | "downloaded"
  | "error";

export interface UpdateProgressEvent {
  status: UpdateProgressStatus;
  version: string;
  downloadedBytes: number;
  totalBytes?: number | null;
  percent?: number | null;
  message?: string | null;
}

export interface StagedUpdateInfo {
  version: string;
  sha256: string;
  stagedDir: string;
  stagedExePath: string;
  zipPath: string;
}

export interface AppSettings {
  mode: AppMode;
  theme: ThemeMode;
  language: Language;
  targetMode: TargetMode;
  activeResolverId: string | null;
  defaultSplitUpstreamId: string;
  fallbackSplitUpstreamIds: string[];
  encryptedOnlyDoh: boolean;
  enableIpv6Doh: boolean;
  bypassLanDomains: boolean;
  closeToTray: boolean;
  autoWatchNetwork: boolean;
  catalogUrl: string;
  favoriteResolverIds: string[];
  settingsVersion?: number;
  windowBounds?: WindowBounds | null;
}

export interface UserBundle {
  schemaVersion: number;
  settings: AppSettings;
  customResolvers: ResolverProfile[];
  splitRules: SplitDnsRule[];
}

export interface AdapterDnsSnapshot {
  interfaceGuid: string;
  interfaceIndex: number;
  name: string;
  description: string;
  isVpn: boolean;
  ipv4Dhcp: boolean;
  ipv4Dns: string[];
  ipv6Enabled?: boolean;
  ipv6Dhcp: boolean;
  ipv6Dns: string[];
  dohFlags: Record<string, number>;
  dohTemplates?: Record<string, string>;
}

export interface NrptRuleSnapshot {
  name: string;
  namespace: string[];
  genericDnsServers: string[];
  comment?: string | null;
  isFlagged: boolean;
  flagReasons: string[];
}

export interface BackupSnapshot {
  id: string;
  label: string;
  createdAt: string;
  adapters: AdapterDnsSnapshot[];
  nrptRules: NrptRuleSnapshot[];
}

export interface WindowsVersionInfo {
  productName: string;
  displayVersion: string;
  buildNumber: number;
  supportsNativeDoh: boolean;
}

export interface VpnSummary {
  active: boolean;
  adapters: string[];
  port53HijackLikely: boolean;
}

export interface Ipv6LeakStatus {
  hasLeakRisk: boolean;
  exposedIpv6Dns: string[];
  detailEn: string;
  detailRu: string;
}

export interface NetworkOverview {
  windows: WindowsVersionInfo;
  isElevated: boolean;
  vpn: VpnSummary;
  ipv6Leak: Ipv6LeakStatus;
  adapters: AdapterDnsSnapshot[];
  defaultGatewayIpv4: string | null;
}

export interface DohTemplateEntry {
  serverIp: string;
  template: string;
  isIpv6: boolean;
}

export interface DohStatusSummary {
  ipv4Templates: number;
  ipv6Templates: number;
  enterpriseDohPolicy: number | null;
  registeredIpv6Ips: string[];
  entries: DohTemplateEntry[];
}

export interface NrptAuditReport {
  totalRules: number;
  flaggedCount: number;
  cleanCount: number;
  rules: NrptRuleSnapshot[];
}

export interface ServiceInstallStatus {
  installed: boolean;
  running: boolean;
  stateLabel: string;
  pipeReachable: boolean;
}

export interface ProxyStats {
  running: boolean;
  listenAddr: string;
  totalQueries: number;
  cacheHits: number;
  cacheEntries: number;
  ruleMatches: number;
  suppressedAaaaOrQuic: number;
  failovers: number;
  errors: number;
}

export type QueryAction =
  | "rule-routed"
  | "default-routed"
  | "lan-bypass"
  | "cache-hit"
  | "suppressed-aaaa"
  | "suppressed-quic"
  | "failover"
  | "error";

export interface QueryEvent {
  seq: number;
  timestamp: string;
  domain: string;
  qtype: number;
  action: QueryAction;
  ruleName?: string | null;
  upstreamId: string;
  latencyMs: number;
  ok: boolean;
}

export interface QueryLogPayload {
  events: QueryEvent[];
  paused: boolean;
}

export interface FullStatusPayload {
  network: NetworkOverview;
  doh: DohStatusSummary;
  nrpt: NrptAuditReport;
  service: ServiceInstallStatus;
  proxyStats: ProxyStats | null;
  settings: AppSettings;
  captivePaused: boolean;
}

export interface AvailabilityEntry {
  resolverId: string;
  status: ResolverStatus;
  latencyMs: number | null;
  httpVersion: string | null;
  resolvedIps: string[];
  bootstrapIp: string | null;
  error: string | null;
}

export interface AvailabilityMatrix {
  checkedAt: string;
  durationMs: number;
  vpnActive: boolean;
  goal: ProbeGoal;
  recommendedIds: string[];
  results: AvailabilityEntry[];
}

export type DomainVerdict =
  | "ok"
  | "geo-blocked403"
  | "sinkholed"
  | "cert-mismatch"
  | "tls-reset"
  | "dns-failed"
  | "timeout";

export interface DeepDomainResult {
  domain: string;
  verdict: DomainVerdict;
  dnsMs: number | null;
  tlsHttpsMs: number | null;
  httpStatus: number | null;
  resolvedIpv4: string[];
  resolvedIpv6: string[];
  dohServerIp?: string | null;
  connectedIp?: string | null;
  detail: string | null;
}

export interface DeepProbeReport {
  resolverId: string;
  resolverName: string;
  dohUrl?: string;
  dohServerIp?: string | null;
  checkedAt: string;
  durationMs: number;
  okCount: number;
  totalCount: number;
  domains: DeepDomainResult[];
}

export type BrowserDnsMode =
  | "system-default"
  | "disabled"
  | "automatic-secure"
  | "custom-secure"
  | "policy-enforced"
  | "not-installed";

export type BrowserPolicyMode = "apply-doh" | "follow-system-dns" | "reset-policy";

export interface BrowserDnsFinding {
  browserId?: string;
  browser: string;
  mode: BrowserDnsMode;
  bypassesSystemDns: boolean;
  dohTemplate: string | null;
  policyScope?: string | null;
  canManagePolicy?: boolean;
  detailEn: string;
  detailRu: string;
}

export interface CaptivePortalStatus {
  detected: boolean;
  online: boolean;
  redirectUrl: string | null;
  detail: string;
}

export interface ApplyActionPlan {
  adapterName: string;
  interfaceGuid: string;
  isVpn: boolean;
  previousIpv4: string[];
  targetIpv4: string[];
  targetIpv6: string[];
  dohTemplate: string | null;
  dohFlags: number | null;
}

export interface ApplyOutcome {
  success: boolean;
  dryRun: boolean;
  backupId: string | null;
  nrptCleaned: number;
  actions: ApplyActionPlan[];
  warnings: string[];
  error: string | null;
}

export interface AddPersonalResolverInput {
  provider: PersonalProvider;
  endpointOrId: string;
  displayName?: string | null;
  deviceName?: string | null;
  extraIpv4: string[];
}
