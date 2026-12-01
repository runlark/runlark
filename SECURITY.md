# Security Policy

## Supported versions

Until the first attested release (#96), only `main` is supported and receives security fixes. Once the
first release ships (#96), only the latest release is supported.

| Version                          | Supported |
| -------------------------------- | --------- |
| `main` (until #96)               | Yes       |
| Latest release (from #96)        | Yes       |
| Older commits and pre-reset tags | No        |

## Reporting a vulnerability

Report suspected vulnerabilities privately through **GitHub Private Vulnerability Reporting**: open the
repository's **Security** tab and use **Report a vulnerability**
(<https://github.com/runlark/runlark/security/advisories/new>).

- Do not open a public issue, pull request or discussion for an undisclosed vulnerability.
- Do not include a step-by-step exploit recipe in public text.
- Include the affected commit (or `runlark --version` once #95 lands), the component, what was expected
  under [ADR 0001](docs/adr/0001-honest-agent-threat-model.md) or [GLOSSARY.md](GLOSSARY.md), and
  redacted reproduction details (never paste live tokens, `auth.json`, OS keyring contents or personal
  transcripts).

## What happens next

1. **Triage:** maintainers review the private report, reproduce the defect and confirm whether it falls
   within the threat model.
2. **Fix:** a fix pull request is prepared and verified through `just check` and Sych before landing on
   `main`.
3. **Public disclosure:** once the fix lands, maintainers open a public issue stating the defect class,
   the redacted evidence and the acceptance criteria — never a step-by-step exploit.
4. **Security advisory:** when a shipped release (#96) contained the defect, a GitHub Security Advisory
   is published alongside the fix.

## Threat model

Runlark's local threat model is the **honest-agent threat model** defined in
[ADR 0001](docs/adr/0001-honest-agent-threat-model.md), using the domain terms in
[GLOSSARY.md](GLOSSARY.md):

- **Current protections on `main`:**
  - The legacy loopback HTTP REST daemon (`crates/runlark-cli`) drops permissive CORS, allows only
    loopback `Host` headers, requires `Content-Type: application/json` on `POST` requests and refuses
    non-loopback `--host` binds (#46). The REST API is temporary and removed in #73.
  - Workflow validators in `crates/runlark-wasm` run under Wasmtime with SHA-256 digest pinning, bounded
    fuel and memory, and no ambient filesystem or network capabilities (workflow graph and validator
    bypass hardening is #151).
  - The self-hosted Team collaboration server (`crates/runlark-server`) stores SHA-256 hashes of bearer
    tokens and checks Team roles on endpoints; full server and sync hardening is tracked in #41 (not yet
    built).
- **Decided protections, not yet built:**
  - Serving the JSON-RPC 2.0 protocol (#68) on a user-only Unix socket with a `--stdio` bridge (#69) and
    removing the legacy TCP REST listener (#73). Any future browser-facing listener will require a
    capability token and reject requests carrying an `Origin` header
    ([ADR 0001](docs/adr/0001-honest-agent-threat-model.md)).
  - Splitting the human Client channel (#69) from each Run's **Agent channel** (#79, decided, not built):
    a per-run MCP server scoped by a per-run token whose tools let an **Agent** report progress, ask a
    Question or attach an Evidence item, and cannot record a **Decision** (**Accept**, Request changes,
    Approve plan), answer a Question, publish a pull request or complete a Task (#53, #55, #79).
  - Moving credentials out of plaintext SQLite (`team_auth_sessions.bearer_token`) into the OS keyring
    with a `0600` file fallback (#104, #106, decided, not built) and redacting sensitive JSON keys at
    write time across event logs and Runner buffers (#152, decided, not built).
  - Isolating every **Harness** and Check inside a **Sandbox** (`SandboxRuntime` port with pinned policy,
    command and egress enforcement, #130, #131, #132 under #44 — decided, not built), which is required
    before any unattended mode ([ADR 0003](docs/adr/0003-board-first-factory-later.md)).

### In scope

- Other web origins or other OS users reaching the local daemon or issuing a Command.
- An **Agent**'s tool surface (or the **Agent channel** once #79 lands) recording a **Decision**
  (**Accept**, Request changes, Approve plan), answering a Question, publishing a pull request or
  completing a Task without a human Actor (#53, #55, #79).
- Credentials, API keys or bearer tokens leaking into logs, SQLite event streams, sync payloads, Evidence
  item blobs or the Team collaboration server (#104, #106, #152).
- Cross-Team access, authentication bypass or privilege escalation on the collaboration server
  (`crates/runlark-server`; known open hardening gaps are tracked publicly under #41, including #117,
  #120 and #124–#128).
- Escapes from Wasmtime guest limits in `crates/runlark-wasm` or, once #131 lands, from the **Sandbox**.

### Out of scope

- **A malicious process running as the same OS user:** it already shares the person's OS account and can
  read local files, sockets or tokens, or run the CLI directly
  ([ADR 0001](docs/adr/0001-honest-agent-threat-model.md)).
- **An Agent turned against the person by prompt injection (before #44):** until the **Sandbox** of #131
  (#44) is built, the **Agent**'s shell inside its **Harness** runs with the person's authority in its
  Worktree and beyond; the person's bound **Accept** **Decision** is the control over what becomes the
  Task's result.
- **A malicious Harness binary:** Runlark drives external **Harness** binaries installed by the person
  and does not defend against a backdoored **Harness** executable.
- **The legacy loopback REST API design itself:** its loopback hardening landed in #46 and the entire TCP
  REST listener is removed by #73 (a concrete bypass of #46's loopback, `Host` or `Content-Type` checks
  on `main` remains reportable).

<!-- markdownlint-disable MD033 -->
<details>
<summary>Русская версия</summary>
<!-- markdownlint-enable MD033 -->

## Поддерживаемые версии

До первого аттестованного релиза (#96) поддерживается и получает исправления безопасности только ветка
`main`. После выхода первого релиза (#96) поддерживается только последний релиз.

| Версия                               | Поддержка |
| ------------------------------------ | --------- |
| `main` (до #96)                      | Да        |
| Последний релиз (начиная с #96)      | Да        |
| Старые коммиты и теги до перезапуска | Нет       |

## Как сообщить об уязвимости

Сообщайте об уязвимостях закрыто через **GitHub Private Vulnerability Reporting**: откройте вкладку
**Security** репозитория и нажмите **Report a vulnerability**
(<https://github.com/runlark/runlark/security/advisories/new>).

- Не создавайте публичную задачу (issue), pull request или обсуждение для нераскрытой уязвимости.
- Не публикуйте пошаговые рецепты эксплуатации.
- Укажите затронутый коммит (или вывод `runlark --version` после #95), компонент, какое ожидание из
  [ADR 0001](docs/adr/0001-honest-agent-threat-model.md) или [GLOSSARY.md](GLOSSARY.md) нарушено и
  очищенные детали воспроизведения (никогда не вставляйте токены, `auth.json`, содержимое системного
  keyring и личные транскрипты).

## Что происходит дальше

1. **Разбор (triage):** мейнтейнеры проверяют закрытое сообщение, воспроизводят дефект и сверяют его с
   моделью угроз.
2. **Исправление:** готовится PR с исправлением, проходящий `just check` и Sych до слияния в `main`.
3. **Публичное раскрытие:** после влития исправления создаётся публичная задача с классом дефекта,
   очищенными доказательствами и критериями приёмки — без пошагового эксплойта.
4. **Рекомендация по безопасности (advisory):** если дефект попал в выпущенный релиз (#96), вместе с
   исправлением публикуется GitHub Security Advisory.

## Модель угроз

Локальная модель угроз Runlark — модель **«честного агента»** из
[ADR 0001](docs/adr/0001-honest-agent-threat-model.md) в терминах [GLOSSARY.md](GLOSSARY.md):

- **Защиты, работающие на `main` сегодня:**
  - Прежний локальный HTTP REST-демон (`crates/runlark-cli`) не отдаёт разрешающий CORS, принимает только
    loopback-заголовки `Host`, требует `Content-Type: application/json` для `POST` и отвергает привязку
    `--host` вне loopback (#46). REST API временный и удаляется в #73.
  - Валидаторы пакетов процессов в `crates/runlark-wasm` исполняются в Wasmtime с проверкой SHA-256
    дайджеста, лимитами fuel и памяти и без доступа к файловой системе или сети (усиление графа стадий и
    обходов валидатора — #151).
  - Self-host сервер совместной работы Team (`crates/runlark-server`) хранит SHA-256-хеши bearer-токенов
    и проверяет роли участников Team; полное усиление сервера и синхронизации выделено в #41 (ещё не
    построено).
- **Принятые решения, которые ещё не построены:**
  - Обслуживание протокола JSON-RPC 2.0 (#68) на Unix-сокете с доступом только владельцу ОС и мостом
    `--stdio` (#69), с удалением TCP REST-слушателя (#73). Любой будущий слушатель для браузера потребует
    capability-токен и будет отвергать запросы с заголовком `Origin`
    ([ADR 0001](docs/adr/0001-honest-agent-threat-model.md)).
  - Разделение человеческого канала Client channel (#69) и **Agent channel** каждого запуска (#79,
    принято, не построено): отдельный на запуск MCP-сервер с токеном запуска, инструменты которого
    позволяют **Agent** отправлять отчёт, задавать Question и прикладывать Evidence item, но не могут
    записать **Decision** (**Accept**, Request changes, Approve plan), ответить на Question,
    опубликовать PR или завершить Task (#53, #55, #79).
  - Перенос учётных данных из открытого поля SQLite (`team_auth_sessions.bearer_token`) в системный
    keyring с резервным файлом `0600` (#104, #106, принято, не построено) и редактирование чувствительных
    ключей JSON при записи в журналы событий и буферы Runner (#152, принято, не построено).
  - Изоляция каждого **Harness** и Check внутри **Sandbox** (порт `SandboxRuntime` с закреплённой
    политикой, контролем команд и сети, #130, #131, #132 в рамках #44 — принято, не построено),
    обязательная до любого автономного режима без присмотра
    ([ADR 0003](docs/adr/0003-board-first-factory-later.md)).

### В рамках политики

- Доступ чужих веб-источников или других пользователей ОС к локальному демону или отправка ими Command.
- Инструменты **Agent** (или **Agent channel** после #79), позволяющие записать **Decision** (**Accept**,
  Request changes, Approve plan), ответить на Question, опубликовать PR или завершить Task без
  человеческого Actor (#53, #55, #79).
- Попадание учётных данных, API-ключей или токенов в журналы, события SQLite, полезную нагрузку
  синхронизации, блобы Evidence item или на сервер совместной работы Team (#104, #106, #152).
- Доступ между разными Team, обход аутентификации или повышение привилегий на сервере совместной работы
  (`crates/runlark-server`; известные открытые задачи усиления публично перечислены в #41, включая #117,
  #120 и #124–#128).
- Выход гостевого модуля из ограничений Wasmtime в `crates/runlark-wasm` или, после #131, из **Sandbox**.

### Вне рамок политики

- **Вредоносный процесс того же пользователя ОС:** он уже работает с правами человека в ОС и может читать
  локальные файлы, сокеты и токены или вызывать CLI напрямую
  ([ADR 0001](docs/adr/0001-honest-agent-threat-model.md)).
- **Agent, обращённый против человека через prompt injection (до #44):** пока не построена песочница
  **Sandbox** из #131 (#44), оболочка **Agent** внутри **Harness** обладает правами человека в своём
  Worktree и за его пределами; контроль того, что становится результатом Task, — привязанное **Decision**
  **Accept** человека.
- **Вредоносный бинарник Harness:** Runlark запускает внешние программы **Harness**, установленные самим
  человеком, и не защищает от скомпрометированного исполняемого файла **Harness**.
- **Сама архитектура прежнего REST API на loopback:** его локальное усиление влито в #46, а весь TCP
  REST-слушатель удаляется в #73 (конкретный обход проверок loopback, `Host` или `Content-Type` из #46 на
  `main` остаётся в рамках политики).

</details>
