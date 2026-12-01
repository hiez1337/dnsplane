# 🌐 DNSPlane

<div align="center">
  <img src="apps/desktop/src-tauri/icons/128x128.png" width="68" height="68" alt="Иконка DNSPlane" />

  <p><strong>Переключатель шифрованного DoH, локальный Split-DNS прокси и сквозная диагностика сети для Windows 10 и 11.</strong></p>

  <img src="docs/screenshots/workspace.png" width="100%" alt="Обзор рабочей области DNSPlane (тёмная тема, демонстрационные данные)" />

  <br />
  <br />

  [![Скачать](https://img.shields.io/badge/Скачать-Windows_x64_ZIP-1b4ed8?logo=windows11&logoColor=white)](https://github.com/hiez1337/dnsplane/releases/latest)
  [![Релиз](https://img.shields.io/github/v/release/hiez1337/dnsplane?label=Release&color=346bf1)](https://github.com/hiez1337/dnsplane/releases/latest)
  [![Tauri](https://img.shields.io/badge/Tauri-2.5-24C8DB?logo=tauri&logoColor=white)](https://v2.tauri.app/)
  [![React](https://img.shields.io/badge/React-19.1-61DAFB?logo=react&logoColor=black)](https://react.dev/)
  [![Rust](https://img.shields.io/badge/Rust-Edition_2024-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org/)
  [![Windows CI](https://github.com/hiez1337/dnsplane/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/hiez1337/dnsplane/actions/workflows/ci.yml)
  [![Лицензия](https://img.shields.io/badge/License-MIT-555.svg)](LICENSE)

  <br />

  [🇬🇧 English](README.md) · **🇷🇺 Русский** · [📋 Каталог резолверов](catalog/resolvers.v1.json) · [📦 Последний релиз](https://github.com/hiez1337/dnsplane/releases/latest)
</div>

---

## 📖 Обзор проекта

**DNSPlane** — лёгкое десктопное приложение и CLI-утилита для настройки шифрованного **DNS over HTTPS (DoH)** в Windows без лишних фоновых процессов.

- **Системный DoH в Windows 11:** записывает `DohFlags` и зашифрованные шаблоны напрямую в параметры адаптеров Windows — после применения программу можно закрыть.
- **Локальный Split-DNS прокси:** опциональная служба Windows (`127.0.0.53:53` / `127.0.0.1` / `::1`) для маршрутизации по доменам, подавления `AAAA`, вырезания `HTTPS`/`SVCB` (QUIC) и поддержки Windows 10.
- **35 проверенных резолверов + свои серверы:** встроенный офлайн-каталог с уровнями доверия, параллельным замером задержек и добавлением персональных адресов **NextDNS**, **AdGuard Private** и **Control D**.
- **Сквозная диагностика:** проверка полного пути **DoH → IP → строгий TLS SNI → HTTP**, read-only аудит Secure DNS в браузерах (Chrome, Edge, Яндекс Браузер, Brave, Vivaldi, Opera / GX, Chromium, Firefox, Zen) и проверка Captive Portal.
- **Безопасность и откат:** режим **Предпросмотра (Dry-Run)** до любых изменений, автоматические бэкапы DNS и правил Windows **NRPT**, **пауза на 5 минут для Wi-Fi** и кнопка **Сброс DHCP**, сохраняющая маршруты активного VPN.

<details>
<summary>🖼️ Дополнительные скриншоты — светлая тема каталога, Split-DNS и E2E диагностика</summary>

<br />

**Каталог резолверов (светлая тема, демонстрационные данные)**
![Каталог резолверов DNSPlane в светлой теме](docs/screenshots/catalog.png)

**Маршрутизация Split-DNS и журнал запросов в памяти**
![Раздел Split-DNS в DNSPlane](docs/screenshots/split-dns.png)

**Сквозная диагностика DoH → TLS → HTTP**
![Раздел Диагностика в DNSPlane](docs/screenshots/diagnostics.png)

</details>

---

## ⚡ Режимы DNS

| | Системный DoH (Windows 11) | Split-DNS прокси (Windows 10 и 11) |
| :--- | :--- | :--- |
| **Фоновый процесс** | Не требуется после применения | Опциональная служба Windows |
| **Область действия** | Системный DNS адаптеров + `DohFlags = 9` / `1` | Маршрутизация по доменам + обход LAN |
| **Фильтрация и откат** | Нативные DoH-шаблоны Windows | Failover `1.5 с`, фильтры `AAAA` и `HTTPS`/`SVCB` |
| **VPN и IPv6** | Автовыбор активного VPN-адаптера (или физического без VPN); Сброс DHCP не трогает VPN; аудит IPv6 | На адаптерах с IPv6 нужен локальный доступ к `::1` по UDP/TCP |

> Нажмите **Ctrl+K** в любом окне, чтобы быстро перейти к нужному разделу, переключить резолвер, запустить проверку или сбросить настройки в DHCP.

---

## 🏗️ Архитектура проекта

```text
dnsplane/
├── catalog/
│   └── resolvers.v1.json       # 35 проверенных DoH/DoT профилей с уровнями доверия
├── crates/
│   ├── dnsplane-core/          # Схема каталога, настройки, правила Split-DNS и валидация
│   ├── dnsplane-probe/         # Параллельный бенчмарк DoH и E2E-проверка DNS -> TLS -> HTTP
│   ├── dnsplane-proxy/         # Локальный шифрованный Split-DNS прокси и журнал в RAM
│   └── dnsplane-win/           # Адаптеры Windows, реестр Native DoH, NRPT, NCSI и служба
└── apps/desktop/
    ├── src/                    # React 19 + TypeScript + Tailwind CSS v4 + иконки Lucide
    └── src-tauri/              # Хост Tauri 2, иконка в трее и CLI на базе Clap
```

---

## ⌨️ Командная строка (CLI)

Портативный `dnsplane.exe` поддерживает CLI-команды с выводом в `--json` и предпросмотром `--dry-run`:

```powershell
.\dnsplane.exe status --json
.\dnsplane.exe switch cloudflare --dry-run --json
.\dnsplane.exe check --json
.\dnsplane.exe probe cloudflare --json
.\dnsplane.exe nrpt status --json
.\dnsplane.exe browser-audit --json
.\dnsplane.exe browser-dns chrome apply --resolver comss --json
.\dnsplane.exe browser-dns chrome follow-os --json
.\dnsplane.exe browser-dns chrome reset --json
.\dnsplane.exe captive-check --json
.\dnsplane.exe backups list --json
.\dnsplane.exe --help
```

---

## 🚀 Быстрый старт и сборка

### Портативная версия
1. Скачайте ZIP-архив `windows-x64` и файл контрольных сумм `SHA256SUMS.txt` из [последнего релиза](https://github.com/hiez1337/dnsplane/releases/latest).
2. Распакуйте архив и запустите `dnsplane.exe`.
3. В разделе **Резолверы** нажмите **Предпросмотр** (иконка глаза), проверьте целевые адаптеры и нажмите **Применить**.

### Сборка из исходников
Потребуются **Rust (stable MSVC + Windows SDK)**, **Node.js 22+**, **pnpm** и **Microsoft Edge WebView2**.

```powershell
cd apps/desktop
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build

cd ../..
cargo test --workspace --locked
cargo build --release --locked -p dnsplane
```

---

## 🔒 Приватность и вдохновение

- **Журнал только в RAM:** Split-DNS прокси хранит в памяти кольцевой буфер максимум на **500 записей**, который можно поставить на паузу или очистить — на диск запросы не пишутся.
- **Прозрачность провайдеров:** выбранный DNS-сервер получает направленные ему запросы. В категории *AI и Dev* используются **сторонние SNI-прокси** — перед их выбором проверьте бейдж доверия в каталоге.
- **Вдохновение интерфейса:** монохромный стиль и цветовая палитра вдохновлены [T3 Code](https://github.com/pingdotgg/t3code) (независимый проект, без аффилиации).

---

<div align="center">
  <sub>Распространяется под лицензией <a href="LICENSE">MIT</a> · Создано для Windows 10 и 11</sub>
</div>
