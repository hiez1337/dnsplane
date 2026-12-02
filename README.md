# DNSPlane

<div align="center">
  <img src="apps/desktop/src-tauri/icons/128x128.png" width="68" height="68" alt="Иконка DNSPlane" />

  <p><strong>Переключатель шифрованного DoH, локальный Split-DNS прокси и сквозная диагностика сети для Windows 10 и 11.</strong></p>

  <img src="docs/screenshots/workspace.png" width="100%" alt="Обзор рабочей области DNSPlane (тёмная тема, демонстрационные данные)" />

  <br />
  <br />

  [![Скачать](https://img.shields.io/badge/Скачать-Windows_x64_ZIP-1b4ed8?logo=windows11&logoColor=white)](https://github.com/hiez1337/dnsplane/releases/latest)
  [![Релиз](https://img.shields.io/github/v/release/hiez1337/dnsplane?label=Release&color=346bf1)](https://github.com/hiez1337/dnsplane/releases/latest)
  [![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://v2.tauri.app/)
  [![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev/)
  [![Rust](https://img.shields.io/badge/Rust-Edition_2024-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org/)
  [![Windows CI](https://github.com/hiez1337/dnsplane/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/hiez1337/dnsplane/actions/workflows/ci.yml)
  [![Лицензия](https://img.shields.io/badge/License-MIT-555.svg)](LICENSE)

  <br />

  **Русский** · [English](README.en.md) · [История изменений](CHANGELOG.md) · [Каталог резолверов](catalog/resolvers.v1.json) · [Последний релиз](https://github.com/hiez1337/dnsplane/releases/latest)
</div>

---

## Обзор проекта

DNSPlane — лёгкое десктопное приложение и CLI-утилита для настройки шифрованного DNS over HTTPS (DoH) в Windows без лишних фоновых процессов.

- **Системный DoH (Windows 11)** записывает `DohFlags` и зашифрованные шаблоны напрямую в параметры адаптеров Windows. По умолчанию закрытие окна полностью завершает `DNSPlane` и все процессы `WebView2` — системный DoH продолжает работать без запущенного приложения.
- **Опциональный трей и одиночный экземпляр**: при желании можно включить сворачивание в трей в *Настройках* (контрастная иконка трея и автоочистка устаревших дублей в `HKCU\Control Panel\NotifyIconSettings`). Повторный запуск `.exe` поднимает открытое или свёрнутое окно, а размер и позиция окна сохраняются между запусками.
- **Локальный Split-DNS прокси** работает как опциональная служба Windows (`127.0.0.53:53` / `127.0.0.1` / `::1`) — для маршрутизации по доменам, подавления `AAAA`, вырезания `HTTPS`/`SVCB` (QUIC) и поддержки Windows 10.
- **35 офлайн-резолверов и свои DoH-профили**: встроенный каталог с уровнями доверия и параллельным замером задержек, а также добавление персональных адресов NextDNS, AdGuard Private и Control D.
- **Сквозная диагностика и Secure DNS браузеров**: проверяет путь `DoH → IP → строгий TLS SNI → HTTP` и Captive Portal, проводит аудит браузеров и управляет политиками Secure DNS в `HKLM\Software\Policies` (через тихий UAC — «Задать DoH», «Как в Windows», «Сбросить политику» для Chrome, Edge, Яндекс Браузера, Brave, Vivaldi, Chromium, Firefox; для Opera / GX и Zen — аудит настроек).
- **Обновление внутри приложения**: проверка релизов на GitHub, структурированный просмотр изменений, загрузка с прогресс-баром, проверка `SHA-256` по `SHA256SUMS.txt` и автоматическая подмена `dnsplane.exe` с перезапуском.
- **Безопасность изменений**: перед любым применением доступен «Предпросмотр» (Dry-Run); автоматически создаются снимки DNS и правил NRPT, есть пауза на 5 минут для Wi-Fi и «Сброс DHCP», не затрагивающий активный VPN.

<details>
<summary>Дополнительные скриншоты: светлая тема каталога, Split-DNS и E2E-диагностика</summary>

<br />

Каталог резолверов (светлая тема, демонстрационные данные)
![Каталог резолверов DNSPlane в светлой теме](docs/screenshots/catalog.png)

Маршрутизация Split-DNS и журнал запросов в памяти
![Раздел Split-DNS в DNSPlane](docs/screenshots/split-dns.png)

Сквозная диагностика DoH → TLS → HTTP
![Раздел Диагностика в DNSPlane](docs/screenshots/diagnostics.png)

</details>

---

## Режимы DNS

| | Системный DoH (Windows 11) | Split-DNS прокси (Windows 10 и 11) |
| :--- | :--- | :--- |
| **Фоновый процесс** | Не требуется после применения | Опциональная служба Windows |
| **Область действия** | Системный DNS адаптеров + `DohFlags = 9` / `1` | Маршрутизация по доменам + обход LAN |
| **Фильтрация и откат** | Нативные DoH-шаблоны Windows | Failover `1.5 с`, фильтры `AAAA` и `HTTPS`/`SVCB` |
| **VPN и IPv6** | Автовыбор активного VPN-адаптера (или физического без VPN); Сброс DHCP не трогает VPN; аудит IPv6 | На адаптерах с IPv6 нужен локальный доступ к `::1` по UDP/TCP |

> Горячие клавиши: `Ctrl+K` открывает палитру команд для быстрого перехода и переключения DNS, `Ctrl+Alt+A` мгновенно переключает тёмную и светлую тему.

---

## Архитектура проекта

```text
dnsplane/
├── catalog/
│   └── resolvers.v1.json       # 35 проверенных DoH/DoT профилей с уровнями доверия
├── crates/
│   ├── dnsplane-core/          # Каталог, настройки, Split-DNS правила и автообновление (SHA-256)
│   ├── dnsplane-probe/         # Бенчмарк DoH, E2E-проба DNS -> TLS -> HTTP и аудит/политики браузеров
│   ├── dnsplane-proxy/         # Локальный шифрованный Split-DNS прокси и журнал в RAM
│   └── dnsplane-win/           # Адаптеры Windows, реестр Native DoH, NRPT, NCSI, UAC и служба
└── apps/desktop/
    ├── src/                    # React 19 + TypeScript + Tailwind CSS v4 + встроенный Inter
    └── src-tauri/              # Хост Tauri 2, single-instance, трей, самообновление и CLI (Clap)
```

---

## Командная строка (CLI)

Портативный `dnsplane.exe` работает и из командной строки, поддерживает вывод в `--json` и предпросмотр `--dry-run`:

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

## Быстрый старт и сборка

### Портативная версия или Scoop
1. Скачайте ZIP-архив `windows-x64` из [последнего релиза](https://github.com/hiez1337/dnsplane/releases/latest) или установите через **Scoop**:
   ```powershell
   scoop install https://raw.githubusercontent.com/hiez1337/dnsplane/main/packaging/scoop/dnsplane.json
   ```
2. Распакуйте `dnsplane.exe` в постоянную папку и запустите — дальнейшие обновления можно устанавливать прямо из раздела *Настройки → О программе* без потери закреплений панели задач.
3. В разделе «Резолверы» нажмите «Предпросмотр» (иконка глаза), проверьте целевые адаптеры и нажмите «Применить».

### Сборка из исходников
Потребуются Rust (stable MSVC + Windows SDK), Node.js 22+, pnpm и Microsoft Edge WebView2.

```powershell
cd apps/desktop
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build

cd ../..
cargo test --workspace --locked
cargo build --release --locked -p dnsplane --features custom-protocol
```

---

## Приватность и вдохновение

Split-DNS прокси держит журнал запросов только в RAM: это кольцевой буфер максимум на 500 записей, который можно поставить на паузу или очистить. На диск запросы не пишутся.

Выбранный DNS-сервер получает направленные ему запросы. В категории *AI и Dev* используются сторонние SNI-прокси, поэтому перед их выбором проверьте бейдж доверия в каталоге.

Монохромный стиль и цветовая палитра интерфейса вдохновлены [T3 Code](https://github.com/pingdotgg/t3code). DNSPlane — независимый проект и не связан с его авторами.

---

<div align="center">
  <sub>Распространяется под лицензией <a href="LICENSE">MIT</a> · Создано для Windows 10 и 11</sub>
</div>
