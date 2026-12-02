import type { Language, ResolverCategory, TrustTier } from "../types/ipc";

export interface Messages {
  startup: {
    loadFailedTitle: string;
    retry: string;
  };
  nav: {
    workspace: string;
    tools: string;
    toggle: string;
    commands: string;
    overview: string;
    resolvers: string;
    splitDns: string;
    diagnostics: string;
    nrptBackups: string;
    settings: string;
  };
  topbar: {
    refresh: string;
    captivePause: string;
    captiveResume: string;
    panicReset: string;
    modeNative: string;
    modeSplit: string;
    vpnOn: string;
    vpnOff: string;
    adminBadge: string;
    standardBadge: string;
    switchLanguage: string;
    switchToLight: string;
    switchToDark: string;
    lightThemeTitle: string;
    darkThemeTitle: string;
    windowMinimize: string;
    windowMaximize: string;
    windowClose: string;
  };
  overview: {
    title: string;
    subtitle: string;
    buildPrefix: string;
    activeProfile: string;
    noProfile: string;
    dohStatus: string;
    encryptedOnly: string;
    autoFallback: string;
    nativeDohReady: string;
    nativeDohLegacy: string;
    vpnStatus: string;
    vpnDetectedDesc: string;
    directConnDesc: string;
    ipv6Guard: string;
    ipv6Protected: string;
    ipv6LeakWarn: string;
    quickSwitch: string;
    adaptersTitle: string;
    colAdapter: string;
    colRole: string;
    colIpv4: string;
    colIpv6: string;
    colDoh: string;
    rolePhysical: string;
    dohPlain: string;
    serviceCardTitle: string;
    serviceRunning: string;
    serviceStopped: string;
    serviceNotInstalled: string;
    serviceDesc: string;
    installService: string;
    uninstallService: string;
    applyBtn: string;
    dryRunBtn: string;
    captiveBanner: string;
    previewBannerTitle: string;
  };
  resolvers: {
    title: string;
    subtitle: string;
    searchPlaceholder: string;
    addPersonal: string;
    testAll: string;
    testing: string;
    allCategories: string;
    colResolver: string;
    colProtocol: string;
    colLatency: string;
    colTrust: string;
    colActions: string;
    apply: string;
    dryRun: string;
    deepProbe: string;
    active: string;
    deleteCustom: string;
    recommendedTag: string;
    dynamicBootstrap: string;
    sniDisclosureTitle: string;
    sniDisclosureBody: string;
    drawerTitle: string;
    providerLabel: string;
    providerNextDns: string;
    providerAdguard: string;
    providerControlD: string;
    providerGeneric: string;
    endpointLabel: string;
    displayNameLabel: string;
    displayNamePlaceholder: string;
    deviceNameLabel: string;
    saveCustom: string;
    cancel: string;
  };
  splitDns: {
    title: string;
    subtitle: string;
    proxyOnline: string;
    proxyOffline: string;
    startProxy: string;
    stopProxy: string;
    installRequired: string;
    rulesTitle: string;
    addRule: string;
    saveRules: string;
    defaultRuleName: string;
    ruleNameAria: string;
    ruleDomainsAria: string;
    deleteRule: string;
    blockAaaa: string;
    stripQuic: string;
    liveLogTitle: string;
    pauseLog: string;
    resumeLog: string;
    clearLog: string;
    emptyLog: string;
    statsQueries: string;
    statsCache: string;
    statsRules: string;
    statsSuppressed: string;
  };
  diagnostics: {
    title: string;
    subtitle: string;
    runDeepProbe: string;
    probing: string;
    runBrowserAudit: string;
    runCaptiveCheck: string;
    selectResolver: string;
    e2eTitle: string;
    browserTitle: string;
    captiveTitle: string;
    noOsChangeBadge: string;
    howItWorksTitle: string;
    step1Title: string;
    step1Desc: string;
    step2Title: string;
    step2Desc: string;
    step3Title: string;
    step3Desc: string;
    step4Title: string;
    step4Desc: string;
    targetDomainsLabel: string;
    dohEndpointLabel: string;
    probingHint: string;
    colDomain: string;
    colPipeline: string;
    colVerdict: string;
    colDnsMs: string;
    colTlsMs: string;
    colIps: string;
    bypassesDns: string;
    followsOs: string;
    noBrowsers: string;
    extraDomainsPlaceholder: string;
    e2eEmptyHint: string;
    captiveEmptyHint: string;
    captiveDetected: string;
    captiveDirect: string;
    captiveOffline: string;
    legendTitle: string;
    legendOk: string;
    legendGeoBlocked: string;
    legendSinkholed: string;
    legendTlsReset: string;
    legendCertMismatch: string;
    legendTimeout: string;
    legendDnsFailed: string;
    httpApiOkHint: string;
    summaryGeoBlocked: string;
    summaryTimeout: string;
    summaryFailed: string;
    viaNode: string;
    dohNoAnswer: string;
    testedIpHint: string;
    stageFailed: string;
    stageSkipped: string;
    stageBlocked: string;
    stageSinkhole: string;
    stageValid: string;
    stageVia: string;
    stageGeoBlocked: string;
    browserTargetResolver: string;
    browserApplyDoh: string;
    browserFollowOs: string;
    browserResetPolicy: string;
    browserPolicyHint: string;
    browserPolicyUnsupported: string;
    browserPolicyUpdatedToast: string;
    browserPolicyScopePrefix: string;
    browserSourceLocal: string;
    browserResetDisabledHint: string;
  };
  nrptBackups: {
    title: string;
    subtitle: string;
    nrptTitle: string;
    cleanFlagged: string;
    noNrpt: string;
    flaggedCountSuffix: string;
    cleanCountSuffix: string;
    backupsTitle: string;
    restoreDns: string;
    restoreWithNrpt: string;
    noBackups: string;
    adaptersUnit: string;
    nrptRulesUnit: string;
    colRule: string;
    colNamespace: string;
    colServers: string;
    colAudit: string;
  };
  settings: {
    title: string;
    subtitle: string;
    appearance: string;
    themeLabel: string;
    themeDark: string;
    themeLight: string;
    themeSystem: string;
    themeShortDark: string;
    themeShortLight: string;
    languageLabel: string;
    dnsEngine: string;
    targetModeLabel: string;
    targetAuto: string;
    targetVpn: string;
    targetPhysical: string;
    targetBoth: string;
    encryptedOnlyLabel: string;
    encryptedOnlyDesc: string;
    ipv6DohLabel: string;
    ipv6DohDesc: string;
    lanBypassLabel: string;
    lanBypassDesc: string;
    closeToTrayLabel: string;
    closeToTrayDesc: string;
    catalogSync: string;
    syncNow: string;
    exportConfig: string;
    importConfig: string;
    aboutTitle: string;
    aboutDesc: string;
    aboutAttribution: string;
    uiInspirationLink: string;
    checkUpdates: string;
    checkingUpdates: string;
    upToDate: string;
    updateAvailable: string;
    openRelease: string;
    updateCheckFailed: string;
    changelogTitle: string;
    downloadUpdate: string;
    downloadingUpdate: string;
    verifyingUpdate: string;
    extractingUpdate: string;
    updateProgressLabel: string;
    updateReady: string;
    restartToUpdate: string;
    installingUpdate: string;
    retryUpdate: string;
    viewOnGithub: string;
    updateAvailableToast: string;
    updateReadyToast: string;
    goToUpdate: string;
    restartNow: string;
  };
  toasts: {
    appliedResolver: string;
    applyFailed: string;
    dhcpRestored: string;
    resetFailed: string;
    captiveResumed: string;
    captivePaused: string;
    captiveFailed: string;
    probedAll: string;
    personalSaved: string;
    customDeleted: string;
    serviceInstalled: string;
    serviceUninstalled: string;
    configExported: string;
    configImported: string;
    splitRulesSaved: string;
    splitProxyStarted: string;
    splitProxyStopped: string;
    nrptCleaned: string;
    backupRestored: string;
    restoreFailed: string;
    catalogSynced: string;
    dismiss: string;
  };
  categories: Record<ResolverCategory, string>;
  trust: Record<TrustTier, string>;
  commandPalette: {
    placeholder: string;
    empty: string;
    groupActions: string;
    groupNavigation: string;
    groupResolvers: string;
    probeSublabel: string;
    resetSublabel: string;
    close: string;
  };
}

export const MESSAGES: Record<Language, Messages> = {
  ru: {
    startup: {
      loadFailedTitle: "Не удалось загрузить сетевой статус DNSPlane",
      retry: "Повторить",
    },
    nav: {
      workspace: "Рабочая область",
      tools: "Инструменты",
      toggle: "Свернуть или развернуть боковую панель",
      commands: "Найти команду",
      overview: "Обзор",
      resolvers: "Резолверы",
      splitDns: "Split-DNS",
      diagnostics: "Диагностика",
      nrptBackups: "NRPT и бэкапы",
      settings: "Настройки",
    },
    topbar: {
      refresh: "Обновить",
      captivePause: "Пауза 5м (Wi-Fi)",
      captiveResume: "Вернуть DNS",
      panicReset: "Сброс DHCP",
      modeNative: "OS Native DoH",
      modeSplit: "Split-DNS Proxy",
      vpnOn: "VPN активен",
      vpnOff: "Прямое соединение",
      adminBadge: "Admin",
      standardBadge: "User",
      switchLanguage: "Переключить язык (RU / EN)",
      switchToLight: "Включить светлую тему",
      switchToDark: "Включить тёмную тему",
      lightThemeTitle: "Светлая тема",
      darkThemeTitle: "Тёмная тема",
      windowMinimize: "Свернуть",
      windowMaximize: "Развернуть",
      windowClose: "Закрыть",
    },
    overview: {
      title: "Сетевой статус",
      subtitle:
        "Нативный Windows DoH (IPv4 + IPv6) без фонового процесса или опциональный Split-DNS прокси.",
      buildPrefix: "Сборка",
      activeProfile: "Активный профиль",
      noProfile: "Системный DHCP или ручная настройка",
      dohStatus: "Режим шифрования DoH",
      encryptedOnly: "Только шифрованный (DohFlags = 9)",
      autoFallback: "Авто с откатом (DohFlags = 1)",
      nativeDohReady: "Готов",
      nativeDohLegacy: "Старая ОС",
      vpnStatus: "Туннель и маршрут",
      vpnDetectedDesc: "С VPN рекомендуем чистые Anycast DoH (Cloudflare, Google, Control D).",
      directConnDesc: "Доступны чистые публичные DoH и профили AI Smart-DNS.",
      ipv6Guard: "Защита от IPv6-утечек",
      ipv6Protected: "Утечек не обнаружено",
      ipv6LeakWarn: "Открытый IPv6 DNS",
      quickSwitch: "Быстрое переключение",
      adaptersTitle: "Активные сетевые адаптеры",
      colAdapter: "Адаптер",
      colRole: "Тип",
      colIpv4: "IPv4 DNS",
      colIpv6: "IPv6 DNS",
      colDoh: "DoH",
      rolePhysical: "Физический",
      dohPlain: "Обычный",
      serviceCardTitle: "Фоновая служба Windows (опционально)",
      serviceRunning: "Запущена · Именованный канал активен",
      serviceStopped: "Установлена, но остановлена",
      serviceNotInstalled: "Не установлена (Portable режим)",
      serviceDesc:
        "Даёт переключение без UAC, локальный Split-DNS прокси и безопасный авто-откат DNS при перезагрузке.",
      installService: "Установить службу",
      uninstallService: "Удалить службу",
      applyBtn: "Применить",
      dryRunBtn: "Предпросмотр",
      captiveBanner:
        "Пауза Captive Portal активна: включён системный DHCP для авторизации в Wi-Fi.",
      previewBannerTitle: "Режим предпросмотра (без изменений в ОС)",
    },
    resolvers: {
      title: "Каталог резолверов",
      subtitle:
        "35 проверенных DoH/DoT серверов с офлайн-каталогом и поддержкой персонального DoH.",
      searchPlaceholder: "Поиск по имени, провайдеру, тегу (gemini, adblock, ipv6)...",
      addPersonal: "Свой DoH",
      testAll: "Проверить все",
      testing: "Проверка...",
      allCategories: "Все",
      colResolver: "Резолвер",
      colProtocol: "Транспорт и IP",
      colLatency: "Задержка",
      colTrust: "Доверие",
      colActions: "Действия",
      apply: "Применить",
      dryRun: "Dry-Run",
      deepProbe: "E2E Тест",
      active: "Активен",
      deleteCustom: "Удалить",
      recommendedTag: "Рекомендуется",
      dynamicBootstrap: "Авто-IP",
      sniDisclosureTitle: "Прозрачность AI Smart-DNS (SNI-прокси)",
      sniDisclosureBody:
        "Резолверы из категории «AI и Dev (РФ)» пускают выбранные AI-домены через сторонний SNI-прокси: TLS остаётся сквозным, но оператор видит SNI и IP. Включайте их точечно через Split-DNS и никогда не используйте для банковских доменов.",
      drawerTitle: "Добавить персональный DoH",
      providerLabel: "Провайдер",
      providerNextDns: "NextDNS (ID профиля)",
      providerAdguard: "AdGuard DNS Private (ID устройства)",
      providerControlD: "Control D Custom (ID резолвера)",
      providerGeneric: "Свой HTTPS DoH URL",
      endpointLabel: "ID профиля или HTTPS URL",
      displayNameLabel: "Название (опционально)",
      displayNamePlaceholder: "Рабочий ноутбук DoH",
      deviceNameLabel: "Имя устройства (для NextDNS)",
      saveCustom: "Сохранить профиль",
      cancel: "Отмена",
    },
    splitDns: {
      title: "Маршрутизация Split-DNS",
      subtitle:
        "Локальный зашифрованный DNS-прокси (127.0.0.53:53) с маршрутизацией по доменам, подавлением AAAA/QUIC и failover 1.5с.",
      proxyOnline: "Прокси активен",
      proxyOffline: "Прокси остановлен",
      startProxy: "Запустить Split-DNS",
      stopProxy: "Остановить",
      installRequired:
        "Для Split-DNS с защитой от перезагрузки установите опциональную службу DNSPlane на вкладке «Обзор».",
      rulesTitle: "Правила маршрутизации",
      addRule: "Добавить правило",
      saveRules: "Сохранить правила",
      defaultRuleName: "Своё правило",
      ruleNameAria: "Название правила",
      ruleDomainsAria: "Домены правила",
      deleteRule: "Удалить правило",
      blockAaaa: "Подавлять AAAA",
      stripQuic: "Резать HTTPS/QUIC",
      liveLogTitle: "Журнал запросов (кольцевой буфер 500 записей, только в RAM)",
      pauseLog: "Пауза",
      resumeLog: "Продолжить",
      clearLog: "Очистить",
      emptyLog:
        "Запросов пока нет. Запустите Split-DNS прокси, чтобы увидеть маршрутизацию в реальном времени.",
      statsQueries: "Запросов",
      statsCache: "Из кэша",
      statsRules: "По правилам",
      statsSuppressed: "AAAA/QUIC фильтр",
    },
    diagnostics: {
      title: "E2E-диагностика и аудит",
      subtitle:
        "Проверка полного пути DoH → IP → TLS SNI → HTTP-статус, аудит Secure DNS в браузерах и Captive Portal.",
      runDeepProbe: "Запустить E2E проверку",
      probing: "Проверка...",
      runBrowserAudit: "Аудит браузеров",
      runCaptiveCheck: "Проверить Captive Portal",
      selectResolver: "Резолвер для проверки",
      e2eTitle: "Проверка доступности AI и Dev доменов",
      browserTitle: "Secure DNS в браузерах (обход системного DNS)",
      captiveTitle: "Проверка портала авторизации (Wi-Fi, отель)",
      noOsChangeBadge: "Не меняет DNS Windows",
      howItWorksTitle: "Как проходит проверка (4 этапа на каждый домен)",
      step1Title: "1. Прямой DoH",
      step1Desc:
        "Запрос A/AAAA напрямую на HTTPS-сервер выбранного резолвера в обход системного DNS.",
      step2Title: "2. Фильтр заглушек",
      step2Desc: "Проверка, что ответ не содержит 0.0.0.0, 127.x или известные sinkhole-адреса.",
      step3Title: "3. TLS + SNI (WebPKI)",
      step3Desc:
        "Прямое подключение к полученному IP:443 с проверкой подлинного сертификата и SNI.",
      step4Title: "4. HTTPS HEAD /",
      step4Desc: "Любой ответ (вкл. 401/404 на API) = маршрут открыт; 403 на AI-вебе = гео-блок.",
      targetDomainsLabel: "Проверяемые домены",
      dohEndpointLabel: "DoH-сервер",
      probingHint: "Отправляем прямые DoH-запросы и проверяем TLS/HTTPS соединение...",
      colDomain: "Домен",
      colPipeline: "Этапы (DNS → IP → TLS → HTTP)",
      colVerdict: "Вердикт",
      colDnsMs: "DNS",
      colTlsMs: "TLS+HTTP",
      colIps: "Ответные IP",
      bypassesDns: "Обходит системный DNS",
      followsOs: "Использует системный DNS",
      noBrowsers: "Профили поддерживаемых браузеров не найдены.",
      extraDomainsPlaceholder: "Доп. домены через запятую...",
      e2eEmptyHint:
        "Выберите резолвер и нажмите «Запустить E2E проверку», чтобы проверить путь DoH → IP → TLS SNI → HTTP без изменения настроек Windows.",
      captiveEmptyHint:
        "Проверяет Microsoft NCSI connecttest.txt, чтобы найти портал авторизации Wi-Fi в отелях и аэропортах.",
      captiveDetected: "Обнаружен Captive Portal",
      captiveDirect: "Прямой интернет (NCSI OK)",
      captiveOffline: "Нет сети или заблокировано",
      legendTitle: "Расшифровка вердиктов",
      legendOk:
        "OK — DNS, подлинный TLS и HTTPS-ответ получены (401/404 на корне API — это норма).",
      legendGeoBlocked: "geo-blocked (403) — TLS прошёл, но сам сервис вернул HTTP 403 по региону.",
      legendSinkholed: "sinkholed — резолвер вернул заглушку (0.0.0.0 или заблокированный IP).",
      legendTlsReset:
        "TLS reset — соединение сброшено на этапе TLS (часто DPI/ТСПУ или недоступный релей).",
      legendCertMismatch: "cert mismatch — сертификат не подходит к домену или не доверен.",
      legendTimeout: "timeout — сервер не успел ответить за лимит времени.",
      legendDnsFailed:
        "DNS failed — DoH-резолвер не ответил или прислал пустой ответ (NXDOMAIN/SERVFAIL).",
      httpApiOkHint: "TLS валиден · ответ корня API",
      summaryGeoBlocked: "гео-блок",
      summaryTimeout: "таймаут",
      summaryFailed: "ошибки",
      viaNode: "узел",
      dohNoAnswer: "DoH не ответил",
      testedIpHint: "Проверен TLS на этом IP",
      stageFailed: "ошибка",
      stageSkipped: "пропущено",
      stageBlocked: "заблокировано",
      stageSinkhole: "заглушка",
      stageValid: "валиден",
      stageVia: "через",
      stageGeoBlocked: "гео-блок",
      browserTargetResolver: "DoH для браузера",
      browserApplyDoh: "Задать DoH",
      browserFollowOs: "Как в Windows",
      browserResetPolicy: "Сбросить политику",
      browserPolicyHint:
        "После изменения перезапустите браузер. Надпись «Управляется организацией» появляется из-за политик Windows и пропадает после нажатия «Сбросить политику».",
      browserPolicyUnsupported:
        "Политики Windows не поддерживаются — настройте Secure DNS внутри браузера.",
      browserPolicyUpdatedToast:
        "Политика DNS браузера обновлена. Перезапустите браузер для применения.",
      browserPolicyScopePrefix: "Политика",
      browserSourceLocal: "Настройки браузера",
      browserResetDisabledHint:
        "Политика Windows не активна — браузер использует собственные настройки",
    },
    nrptBackups: {
      title: "Политики NRPT и резервные копии",
      subtitle:
        "Очистка устаревших записей Windows NRPT и атомарное восстановление сетевых настроек.",
      nrptTitle: "Таблица правил NRPT (DnsPolicyConfig)",
      cleanFlagged: "Очистить проблемные правила",
      noNrpt: "Активных записей NRPT в системе нет.",
      flaggedCountSuffix: "проблемн.",
      cleanCountSuffix: "чистых",
      backupsTitle: "Резервные копии DNS (атомарные снимки)",
      restoreDns: "Восстановить DNS",
      restoreWithNrpt: "DNS + NRPT",
      noBackups: "Резервные копии появятся автоматически перед первым изменением DNS.",
      adaptersUnit: "адаптеров",
      nrptRulesUnit: "правил NRPT",
      colRule: "Правило",
      colNamespace: "Пространство имён",
      colServers: "Серверы",
      colAudit: "Статус аудита",
    },
    settings: {
      title: "Настройки",
      subtitle: "Поведение движка Windows DoH, оформление, язык и синхронизация каталога.",
      appearance: "Внешний вид",
      themeLabel: "Цветовая тема",
      themeDark: "Тёмная",
      themeLight: "Светлая",
      themeSystem: "Системная",
      themeShortDark: "Т",
      themeShortLight: "С",
      languageLabel: "Язык интерфейса",
      dnsEngine: "Движок Windows DNS",
      targetModeLabel: "Целевые адаптеры",
      targetAuto: "Авто (VPN если активен, иначе физические)",
      targetVpn: "Только VPN / TUN адаптеры",
      targetPhysical: "Только физические Ethernet / Wi-Fi",
      targetBoth: "И VPN, и физические адаптеры",
      encryptedOnlyLabel: "Строгий режим Encrypted Only (DohFlags = 9)",
      encryptedOnlyDesc: "Запрещает откат на открытый UDP/53 в режиме Windows 11 Native DoH.",
      ipv6DohLabel: "Регистрировать IPv6 DoH шаблоны",
      ipv6DohDesc:
        "Автоматически отключается для IPv4-only профилей AI Smart-DNS, чтобы избежать утечек.",
      lanBypassLabel: "Авто-обход локальных доменов (.local, .lan, NCSI)",
      lanBypassDesc:
        "Корпоративные домены Active Directory и роутера не отправляются во внешний DoH.",
      closeToTrayLabel: "Сворачивать в трей при закрытии окна",
      closeToTrayDesc:
        "Когда выключено (по умолчанию), крестик полностью завершает DNSPlane и WebView2. Когда включено, на Windows 11 новый значок появляется в меню скрытых значков (^) у часов — перетащите его на панель задач, чтобы закрепить.",
      catalogSync: "Каталог и перенос конфигурации",
      syncNow: "Обновить каталог с GitHub",
      exportConfig: "Экспорт JSON",
      importConfig: "Импорт JSON",
      aboutTitle: "О программе DNSPlane",
      aboutDesc:
        "Открытый Windows-менеджер зашифрованного DNS, DoH (IPv4+IPv6) и Split-DNS на Rust и Tauri v2.",
      aboutAttribution:
        "Монохромный стиль интерфейса вдохновлён T3 Code (github.com/pingdotgg/t3code). DNSPlane — независимый проект с открытым исходным кодом, не связанный с Ping Labs.",
      uiInspirationLink: "Вдохновение интерфейса: T3 Code",
      checkUpdates: "Проверить обновления",
      checkingUpdates: "Проверка...",
      upToDate: "Установлена последняя версия",
      updateAvailable: "Вышла версия",
      openRelease: "Открыть релиз",
      updateCheckFailed: "Не удалось проверить обновления",
      changelogTitle: "Что нового",
      downloadUpdate: "Скачать обновление",
      downloadingUpdate: "Загрузка",
      verifyingUpdate: "Проверка SHA-256...",
      extractingUpdate: "Распаковка обновления...",
      updateProgressLabel: "Ход обновления",
      updateReady: "Обновление скачано и проверено (SHA-256)",
      restartToUpdate: "Перезапустить и обновить",
      installingUpdate: "Применение обновления и перезапуск...",
      retryUpdate: "Повторить",
      viewOnGithub: "GitHub",
      updateAvailableToast: "Доступна новая версия DNSPlane",
      updateReadyToast: "Обновление скачано и готово к установке",
      goToUpdate: "Обновить",
      restartNow: "Перезапустить",
    },
    toasts: {
      appliedResolver: "Включён профиль",
      applyFailed: "Не удалось применить настройки",
      dhcpRestored: "Системный DHCP восстановлен, кэш DNS очищен",
      resetFailed: "Не удалось сбросить DNS",
      captiveResumed: "Профиль DNS возвращён",
      captivePaused: "Пауза для Wi-Fi на 5 минут включена",
      captiveFailed: "Не удалось переключить паузу Captive Portal",
      probedAll: "Проверено серверов",
      personalSaved: "Личный DoH сохранён",
      customDeleted: "Свой профиль удалён",
      serviceInstalled: "Служба DNSPlaneService установлена и запущена",
      serviceUninstalled: "Служба DNSPlaneService удалена",
      configExported: "Настройки сохранены в dnsplane-config.json",
      configImported: "Настройки загружены",
      splitRulesSaved: "Правила Split-DNS сохранены",
      splitProxyStarted: "Split-DNS прокси запущен",
      splitProxyStopped: "Split-DNS прокси остановлен",
      nrptCleaned: "Удалено проблемных правил NRPT",
      backupRestored: "Восстановлен бэкап",
      restoreFailed: "Не удалось восстановить бэкап",
      catalogSynced: "Каталог обновлён",
      dismiss: "Закрыть",
    },
    categories: {
      "ai-access": "AI и Dev (РФ)",
      speed: "Скорость",
      privacy: "Приватность",
      adblock: "Антиреклама",
      family: "Семья",
      domestic: "РФ чистые",
      custom: "Свои",
    },
    trust: {
      "clean-public": "Чистый публичный",
      "filtered-public": "С фильтрацией",
      "third-party-sni-proxy": "Сторонний SNI-прокси",
    },
    commandPalette: {
      placeholder: "Введите команду, раздел или имя резолвера...",
      empty: "Ничего не найдено.",
      groupActions: "Быстрые действия",
      groupNavigation: "Навигация",
      groupResolvers: "Применить резолвер",
      probeSublabel: "Матрица задержек DoH",
      resetSublabel: "DHCP + очистка кэша",
      close: "Закрыть",
    },
  },
  en: {
    startup: {
      loadFailedTitle: "Failed to load DNSPlane network status",
      retry: "Retry",
    },
    nav: {
      workspace: "Workspace",
      tools: "Tools",
      toggle: "Toggle sidebar",
      commands: "Find a command",
      overview: "Overview",
      resolvers: "Resolvers",
      splitDns: "Split-DNS",
      diagnostics: "Diagnostics",
      nrptBackups: "NRPT & Backups",
      settings: "Settings",
    },
    topbar: {
      refresh: "Refresh",
      captivePause: "Pause 5m (Wi-Fi)",
      captiveResume: "Resume DNS",
      panicReset: "Panic DHCP",
      modeNative: "OS Native DoH",
      modeSplit: "Split-DNS Proxy",
      vpnOn: "VPN Active",
      vpnOff: "Direct Link",
      adminBadge: "Admin",
      standardBadge: "User",
      switchLanguage: "Switch language (RU / EN)",
      switchToLight: "Switch to light theme",
      switchToDark: "Switch to dark theme",
      lightThemeTitle: "Light theme",
      darkThemeTitle: "Dark theme",
      windowMinimize: "Minimize",
      windowMaximize: "Maximize",
      windowClose: "Close",
    },
    overview: {
      title: "Network Overview",
      subtitle:
        "Zero-daemon Windows Native IPv4+IPv6 DoH by default, plus optional local Split-DNS proxy.",
      buildPrefix: "Build",
      activeProfile: "Active Profile",
      noProfile: "System DHCP / Custom OS DNS",
      dohStatus: "DoH Enforcement",
      encryptedOnly: "Encrypted Only (DohFlags = 9)",
      autoFallback: "Auto with Fallback (DohFlags = 1)",
      nativeDohReady: "Ready",
      nativeDohLegacy: "Legacy OS",
      vpnStatus: "Tunnel & Routing",
      vpnDetectedDesc:
        "Clean anycast DoH (Cloudflare / Google / Control D) recommended alongside VPN.",
      directConnDesc: "Both clean public DoH and targeted AI Smart-DNS profiles are available.",
      ipv6Guard: "IPv6 Leak Guard",
      ipv6Protected: "No IPv6 DNS leaks detected",
      ipv6LeakWarn: "Unencrypted IPv6 DNS detected",
      quickSwitch: "Quick Switch",
      adaptersTitle: "Active Network Adapters",
      colAdapter: "Adapter",
      colRole: "Role",
      colIpv4: "IPv4 DNS",
      colIpv6: "IPv6 DNS",
      colDoh: "DoH",
      rolePhysical: "Physical",
      dohPlain: "Plain",
      serviceCardTitle: "Optional Windows Background Service",
      serviceRunning: "Running · Named Pipe Ready",
      serviceStopped: "Installed · Stopped",
      serviceNotInstalled: "Not Installed (Portable Mode)",
      serviceDesc:
        "Enables zero-UAC profile switching, local Split-DNS proxy, and crash/reboot-safe DNS auto-restore.",
      installService: "Install Service",
      uninstallService: "Uninstall Service",
      applyBtn: "Apply",
      dryRunBtn: "Dry-Run",
      captiveBanner:
        "Captive Portal Pause is active: system DHCP restored temporarily for Wi-Fi login.",
      previewBannerTitle: "Dry-Run Preview (no OS changes applied)",
    },
    resolvers: {
      title: "Resolver Catalog",
      subtitle:
        "35 verified encrypted DoH/DoT resolvers with offline-first catalog & Personal DoH support.",
      searchPlaceholder: "Search by name, provider, tag (gemini, adblock, ipv6)...",
      addPersonal: "Personal DoH",
      testAll: "Probe All",
      testing: "Probing...",
      allCategories: "All",
      colResolver: "Resolver",
      colProtocol: "Transport & IPs",
      colLatency: "Latency",
      colTrust: "Trust Tier",
      colActions: "Actions",
      apply: "Apply",
      dryRun: "Dry-Run",
      deepProbe: "E2E Probe",
      active: "Active",
      deleteCustom: "Delete",
      recommendedTag: "Recommended",
      dynamicBootstrap: "Auto-IP",
      sniDisclosureTitle: "AI Smart-DNS (SNI Proxy) Disclosure",
      sniDisclosureBody:
        "Resolvers under AI & Dev route selected AI domains via a third-party SNI proxy (TLS remains end-to-end, but the operator observes SNI and client IP). Prefer Split-DNS scoping and never use for banking.",
      drawerTitle: "Add Personal DoH Endpoint",
      providerLabel: "Provider",
      providerNextDns: "NextDNS (Profile ID)",
      providerAdguard: "AdGuard DNS Private (Device ID)",
      providerControlD: "Control D Custom (Resolver ID)",
      providerGeneric: "Custom HTTPS DoH URL",
      endpointLabel: "Profile ID or HTTPS URL",
      displayNameLabel: "Display Name (optional)",
      displayNamePlaceholder: "Work Laptop DoH",
      deviceNameLabel: "Device Label (NextDNS)",
      saveCustom: "Save Resolver",
      cancel: "Cancel",
    },
    splitDns: {
      title: "Split-DNS Routing",
      subtitle:
        "Local encrypted DNS proxy (127.0.0.53:53) with per-domain rules, AAAA/QUIC stripping, and 1.5s failover.",
      proxyOnline: "Proxy Running",
      proxyOffline: "Proxy Stopped",
      startProxy: "Start Split-DNS",
      stopProxy: "Stop Proxy",
      installRequired:
        "Install the optional DNSPlane Windows Service on Overview to run Split-DNS with reboot safety.",
      rulesTitle: "Domain Routing Rules",
      addRule: "Add Rule",
      saveRules: "Save Rules",
      defaultRuleName: "Custom Rule",
      ruleNameAria: "Rule name",
      ruleDomainsAria: "Rule domains",
      deleteRule: "Delete rule",
      blockAaaa: "Suppress AAAA",
      stripQuic: "Strip HTTPS/QUIC",
      liveLogTitle: "Live Query Log (bounded 500-entry RAM ring buffer)",
      pauseLog: "Pause",
      resumeLog: "Resume",
      clearLog: "Clear",
      emptyLog: "No queries yet. Start the Split-DNS proxy to inspect live routing decisions.",
      statsQueries: "Queries",
      statsCache: "Cache Hits",
      statsRules: "Rule Matches",
      statsSuppressed: "AAAA/QUIC Stripped",
    },
    diagnostics: {
      title: "E2E Diagnostics & Audit",
      subtitle:
        "End-to-end DoH → IP → TLS SNI → HTTP check, Browser Secure DNS audit, and Captive Portal detector.",
      runDeepProbe: "Run E2E Probe",
      probing: "Probing...",
      runBrowserAudit: "Audit Browsers",
      runCaptiveCheck: "Check Captive Portal",
      selectResolver: "Target Resolver",
      e2eTitle: "AI & Dev End-to-End Reachability",
      browserTitle: "Browser Secure DNS Audit (System DNS Bypass Check)",
      captiveTitle: "Captive Portal Detection",
      noOsChangeBadge: "Does not change Windows DNS",
      howItWorksTitle: "How the check works (4 stages per domain)",
      step1Title: "1. Direct DoH",
      step1Desc:
        "Sends A/AAAA query directly to the chosen resolver's HTTPS endpoint, bypassing OS DNS.",
      step2Title: "2. Sinkhole Filter",
      step2Desc: "Rejects 0.0.0.0, loopback, or known sinkhole/blocked IP answers.",
      step3Title: "3. TLS + SNI (WebPKI)",
      step3Desc:
        "Connects directly to the resolved IP:443 with real SNI & strict certificate validation.",
      step4Title: "4. HTTPS HEAD /",
      step4Desc:
        "Any valid HTTPS reply (incl. 401/404 on API roots) = reachable; 403 on AI web = geo-blocked.",
      targetDomainsLabel: "Target domains",
      dohEndpointLabel: "DoH endpoint",
      probingHint: "Sending direct DoH queries and verifying TLS/HTTPS reachability...",
      colDomain: "Domain",
      colPipeline: "Stages (DNS → IP → TLS → HTTP)",
      colVerdict: "Verdict",
      colDnsMs: "DNS",
      colTlsMs: "TLS+HTTP",
      colIps: "Resolved IPs",
      bypassesDns: "Bypasses OS DNS",
      followsOs: "Follows OS DNS",
      noBrowsers: "No supported browser profiles detected.",
      extraDomainsPlaceholder: "Optional extra domains...",
      e2eEmptyHint:
        "Select a resolver and run E2E Probe to test DoH → IP → TLS SNI → HTTP reachability without changing Windows DNS.",
      captiveEmptyHint:
        "Tests Microsoft NCSI connecttest.txt to detect hotel/airport Wi-Fi login portals.",
      captiveDetected: "Captive Portal Detected",
      captiveDirect: "Direct Internet (NCSI OK)",
      captiveOffline: "Offline / Blocked",
      legendTitle: "Verdict guide",
      legendOk:
        "OK — DNS resolved, strict TLS verified, and HTTPS responded (401/404 on API roots is expected).",
      legendGeoBlocked:
        "geo-blocked (403) — TLS succeeded, but the remote AI service rejected the region with HTTP 403.",
      legendSinkholed: "sinkholed — resolver returned a null-route (0.0.0.0) or blocked IP.",
      legendTlsReset:
        "TLS reset — connection was reset during TLS handshake (DPI/ISP interference or dead relay).",
      legendCertMismatch:
        "cert mismatch — TLS certificate does not match the hostname or is untrusted.",
      legendTimeout: "timeout — target IP did not respond before the timeout.",
      legendDnsFailed: "DNS failed — DoH resolver failed to answer or returned no A records.",
      httpApiOkHint: "TLS valid · API root status",
      summaryGeoBlocked: "geo-blocked",
      summaryTimeout: "timeout",
      summaryFailed: "failed",
      viaNode: "via",
      dohNoAnswer: "DoH unreachable",
      testedIpHint: "TLS verified on this IP",
      stageFailed: "failed",
      stageSkipped: "skipped",
      stageBlocked: "blocked",
      stageSinkhole: "sinkhole",
      stageValid: "valid",
      stageVia: "via",
      stageGeoBlocked: "geo-blocked",
      browserTargetResolver: "Browser DoH target",
      browserApplyDoh: "Set DoH",
      browserFollowOs: "Follow OS DNS",
      browserResetPolicy: "Reset policy",
      browserPolicyHint:
        "Restart the browser after changes. The 'Managed by organization' label is standard for Windows policies and disappears after Reset policy.",
      browserPolicyUnsupported:
        "Windows DNS policies unsupported — configure Secure DNS inside browser settings.",
      browserPolicyUpdatedToast: "Browser DNS policy updated. Restart the browser to apply.",
      browserPolicyScopePrefix: "Policy",
      browserSourceLocal: "Browser settings",
      browserResetDisabledHint: "No Windows policy active — browser uses its own settings",
    },
    nrptBackups: {
      title: "NRPT Policies & Backups",
      subtitle:
        "Clean stale Windows NRPT overrides safely and restore atomic DNS snapshots in one click.",
      nrptTitle: "Windows NRPT Rules (DnsPolicyConfig)",
      cleanFlagged: "Clean Flagged Rules",
      noNrpt: "No active NRPT rules found in the registry.",
      flaggedCountSuffix: "flagged",
      cleanCountSuffix: "clean",
      backupsTitle: "DNS Backups (Atomic Snapshots)",
      restoreDns: "Restore DNS",
      restoreWithNrpt: "DNS + NRPT",
      noBackups: "Backups are created automatically before any DNS or NRPT change.",
      adaptersUnit: "adapters",
      nrptRulesUnit: "NRPT rules",
      colRule: "Rule",
      colNamespace: "Namespace",
      colServers: "DNS Servers",
      colAudit: "Audit Status",
    },
    settings: {
      title: "Settings",
      subtitle:
        "Windows DoH engine behavior, appearance, language, and offline-first catalog sync.",
      appearance: "Appearance",
      themeLabel: "Color Theme",
      themeDark: "Dark",
      themeLight: "Light",
      themeSystem: "System",
      themeShortDark: "D",
      themeShortLight: "L",
      languageLabel: "Interface Language",
      dnsEngine: "Windows DNS Engine",
      targetModeLabel: "Target Adapters",
      targetAuto: "Auto (VPN if active, else Physical)",
      targetVpn: "VPN / TUN adapters only",
      targetPhysical: "Physical Ethernet / Wi-Fi only",
      targetBoth: "Both VPN and Physical",
      encryptedOnlyLabel: "Strict Encrypted Only (DohFlags = 9)",
      encryptedOnlyDesc:
        "Prevents silent fallback to plaintext UDP/53 when using Windows 11 Native DoH.",
      ipv6DohLabel: "Register IPv6 DoH Templates",
      ipv6DohDesc:
        "Automatically skipped for IPv4-only AI Smart-DNS profiles to prevent IPv6 leaks.",
      lanBypassLabel: "Auto-bypass local & corporate domains (.local, .lan, NCSI)",
      lanBypassDesc: "Keeps local router and Active Directory queries off public DoH upstreams.",
      closeToTrayLabel: "Minimize to system tray on window close",
      closeToTrayDesc:
        "When off (default), closing the window exits DNSPlane and WebView2 completely. When on, Windows 11 places new tray icons in the hidden icons (^) flyout near the clock — drag it to the taskbar to pin.",
      catalogSync: "Catalog & Configuration Backup",
      syncNow: "Sync Catalog from GitHub",
      exportConfig: "Export JSON",
      importConfig: "Import JSON",
      aboutTitle: "About DNSPlane",
      aboutDesc:
        "Open-source Windows encrypted DNS, IPv4+IPv6 DoH, and Split-DNS manager built in Rust & Tauri v2.",
      aboutAttribution:
        "Monochrome UI aesthetic inspired by T3 Code (github.com/pingdotgg/t3code). DNSPlane is an independent open-source project and is not affiliated with Ping Labs.",
      uiInspirationLink: "UI Inspiration: T3 Code",
      checkUpdates: "Check for updates",
      checkingUpdates: "Checking...",
      upToDate: "You are on the latest version",
      updateAvailable: "Update available",
      openRelease: "Open release",
      updateCheckFailed: "Could not check for updates",
      changelogTitle: "What's new",
      downloadUpdate: "Download update",
      downloadingUpdate: "Downloading",
      verifyingUpdate: "Verifying SHA-256...",
      extractingUpdate: "Extracting update...",
      updateProgressLabel: "Update progress",
      updateReady: "Update downloaded & verified (SHA-256)",
      restartToUpdate: "Restart & update",
      installingUpdate: "Applying update & restarting...",
      retryUpdate: "Retry",
      viewOnGithub: "GitHub",
      updateAvailableToast: "New DNSPlane version available",
      updateReadyToast: "Update downloaded and ready to install",
      goToUpdate: "Update",
      restartNow: "Restart",
    },
    toasts: {
      appliedResolver: "Applied profile",
      applyFailed: "Apply failed",
      dhcpRestored: "DHCP DNS restored & cache flushed",
      resetFailed: "Reset failed",
      captiveResumed: "DNS profile resumed",
      captivePaused: "Paused for Captive Portal (5 min)",
      captiveFailed: "Failed to toggle Captive Portal pause",
      probedAll: "Probed resolvers",
      personalSaved: "Personal DoH resolver saved",
      customDeleted: "Custom resolver removed",
      serviceInstalled: "DNSPlaneService installed & running",
      serviceUninstalled: "DNSPlaneService uninstalled",
      configExported: "Exported dnsplane-config.json",
      configImported: "Configuration imported",
      splitRulesSaved: "Split-DNS rules saved",
      splitProxyStarted: "Split-DNS proxy started",
      splitProxyStopped: "Split-DNS proxy stopped",
      nrptCleaned: "Cleaned flagged NRPT rule(s)",
      backupRestored: "Restored backup",
      restoreFailed: "Backup restore failed",
      catalogSynced: "Catalog synced",
      dismiss: "Close",
    },
    categories: {
      "ai-access": "AI & Dev (RF)",
      speed: "Speed",
      privacy: "Privacy",
      adblock: "AdBlock",
      family: "Family",
      domestic: "Regional Clean",
      custom: "Custom",
    },
    trust: {
      "clean-public": "Clean Public",
      "filtered-public": "Filtered Public",
      "third-party-sni-proxy": "3rd-Party SNI Proxy",
    },
    commandPalette: {
      placeholder: "Type a command, view, or resolver name...",
      empty: "No matching results.",
      groupActions: "Quick Actions",
      groupNavigation: "Navigation",
      groupResolvers: "Apply Resolver",
      probeSublabel: "DoH latency matrix",
      resetSublabel: "DHCP + Flush cache",
      close: "Close",
    },
  },
};
