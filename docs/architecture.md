# Архитектура нового Runlark

Это целевая архитектура из [нового плана](new-plan.md), а не перечень реализованных компонентов.
Bootstrap содержит документацию и инструменты проверки; runtime начинается с этапа A0.

## Владение

| Компонент       | Владеет                                                                     | Не принимает на себя                 |
| --------------- | --------------------------------------------------------------------------- | ------------------------------------ |
| DSH UI          | отображение доски, чата, результатов, пользовательское UI-состояние         | durable workflow state               |
| DSH Host bridge | адаптация команд и событий, связь с AgentSession                            | самостоятельные решения о run        |
| DSH runtime     | разговор, модель, контекст, tools, agent loop                               | приёмка задачи                       |
| Rust daemon     | Task/Run/Step/Attempt, команды, очередь, решения, worktrees, восстановление | вызовы моделей напрямую              |
| SQLite + CAS    | локальные записи и журнал, outbox, артефакты                                | неявная общая командная истина       |
| WASM host       | capabilities, bounded execution, версии пакетов                             | доверие произвольному Node host коду |
| Optional server | общая доска, права, порядок команд, назначения runner, история              | исполнение кода по умолчанию         |

## Планируемые границы исходников

Границы создаются вместе с первой реализацией, без пустых crates и фиктивных адаптеров.

```text
crates/runlark-domain/              pure types, commands, events, transitions
crates/runlark-domain/src/kernel/   Aeneas-extractable pure deciders (Decider, fold)
crates/runlark-local/               SQLite repositories, writer, journal/outbox, recovery
crates/runlark-protocol/            JSON-RPC 2.0 v1 DTOs, handshake, method registry, schema export
crates/runlark-cli/                 CLI and local daemon composition
crates/runlark-cli/src/application/ application services, command flow, AfterCommit fan-out
crates/runlark-wasm/                versioned WIT host and package validation
crates/runlark-server/              optional collaboration, after solo alpha
packages/dsh-plugin/                host bridge, tools, managed DSH profile
web/                                reusable React UI and FEOD modules mounted through DSH
wit/                                versioned plugin contracts
```

Контракт клиентского протокола описан в [docs/protocol.md](protocol.md) и [ADR 0005](adr/0005-cli-and-json-rpc-server.md); `runlark-protocol` не зависит от остальных крейтов рабочего пространства.

Domain не зависит от storage/runtime/I/O. Файловые базы SQLite открываются с `journal_mode = WAL`, а
каждое соединение задаёт `synchronous = FULL`, `foreign_keys = ON` и `busy_timeout = 5000`: local
writer атомарно фиксирует переход, журнал и outbox на диске до запуска внешних effects. CLI, UI и
chat tools используют одну command layer. Авторизация проверяется на границе и перед внешним
действием. Decisions и publish ожидают конкретную ревизию результата. Unknown delivery не
повторяется с новой identity.

При запуске `runlark-local` проверяет, что применённые миграции `schema_migrations` образуют точный
префикс встроенного списка с совпадающими SHA-256 контрольными суммами SQL; несовместимая база
отвергается без записи. Перед применением ожидающих миграций к существующей базе создаётся и
проверяется (`PRAGMA integrity_check`) резервная копия `VACUUM INTO` в `<data_dir>/backups/` (`0700`
на каталог, `0600` на файл, хранятся три самые новые копии).

## Тактические строительные блоки (ADR 0002, ADR 0009)

Миграция агрегатов идёт поэтапно через четыре строительных блока, проверяемых `easement`:

- **Decider kernel** (`crates/runlark-domain/src/kernel/`, компонент `runlark-domain-kernel`) —
  трейт `Decider` (`initial_state`, `decide`, `evolve`) и `fold`. Код ограничен подмножеством Rust,
  извлекаемым через Charon и Aeneas в Lean 4 (`just lint-kernel`): только `core`/`alloc`/`std`,
  без внешних crate-ов (`serde`, `thiserror`), `async`, `dyn`, `unsafe`, interior mutability и `while`/`loop`.
- **Repository** (`crates/runlark-local/src/repository.rs`) — трейт `Repository<D>` с `Loaded<S>`
  (`Revision(0)` для отсутствующей записи) и сохранением `UPDATE … WHERE … AND revision = ?`,
  возвращающим типизированный `StorageError::RevisionMismatch { expected, actual }`.
- **Application service** (`crates/runlark-cli/src/application/`, компонент `runlark-cli-application`) —
  синхронные функции над `&mut Connection`, исполняющие команду через `command_flow::execute`
  в одной `IMMEDIATE`-транзакции (журнал идемпотентности -> `load` -> `decide`/`fold` -> `save` ->
  журнал событий -> запись команды) и единую рассылку после commit (`AfterCommit::committed`).
  Перевод `AppError` в HTTP выполняется только в `routes/error.rs`.
- **Process managers** (`crates/runlark-cli/src/process/<name>.rs`, по мере появления сценариев между
  агрегатами) — реагируют на зафиксированные события, хранят только собственную контрольную точку и
  вызывают изменения состояния исключительно через application service-ы.

Мигрированный сценарий: обновление плана задачи (solo-путь `POST /api/v1/tasks/{id}/plan` и чат
`/plan`) проходит через `PlanDecider`, `TaskPlanRepository` и `application::work_planning::update_plan`.

До первого файла или импорта объявить реальные компоненты в `easement.yml`, выполнить
`easement explain`/`propose` и включить `easement check --require-evidence` в `just check`.
Scope guard не разрешает добавлять продуктовый код до подключения этих гейтов.

## DSH spike

Зафиксировать commit DSH и supported API. Проверить managed session admission, cwd/permissions,
UI mounting, события, остановку и отдельные перезапуски. При необходимости controller patch
живет в одном адаптере с контрактными тестами. SDK worker не подменяет проверку Host bridge.

Frontend сохраняет React/Mantine adapters, Reatom v1001/Form, Paraglide и FEOD. DSH composition
требует проверки совместимости; это не разрешение менять router или вводить `@reatom/jsx`.
Перед UI-работой: Impeccable context/playbook/craft floor и modern-web-guidance; после —
живые desktop/mobile сценарии, detect и настоящие compiler/lint/architecture/interaction gates.

## Сохранение дизайна

[web/DESIGN.md](../web/DESIGN.md) скопирован из legacy без изменения.
Legacy UI kit и brand assets остаются в исходном репозитории до переноса настоящего интерфейса.
Не переносить старый API/Work/Temporal runtime как скрытую зависимость новой доски.
