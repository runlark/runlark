# Архитектура Runlark

Этот документ описывает `main` на коммите слияния; у каждого решённого, но ещё не построенного пункта
указаны ADR и номер задачи, а у выводимых компонентов — задача их удаления. Термины предметной области
определены в [GLOSSARY.md](../GLOSSARY.md).

## Ограниченные контексты

| Контекст                     | Владеет (термины глоссария)                                                                                                                                                                                                                     | Код сегодня                                                                                                                                                                                                                                                                                                                                                                        | Отношение                                                                                                     |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| Work planning                | Task, Quick fix, Plan, Project, Column                                                                                                                                                                                                          | `runlark-domain` (`kernel/plan.rs`, `task.rs`, `project.rs`); `runlark-local` (`task_repository.rs`, `task_store.rs`, `project_store.rs`, `board_projection.rs`); `runlark-cli` (`application/work_planning.rs`)                                                                                                                                                                   | Вверх по потоку от Execution; вычисляемые `Column` — [ADR 0008](adr/0008-board-columns-are-computed.md), #101 |
| Execution                    | Run, Stage, Step, Session, Attempt, Repair, Question, Waiting for answer, Waiting for acceptance, Slot, Queue, Admission, Worktree, Cancel requested, Stopped, Interrupted, Unknown, Reconciliation, Quarantined run, Budget, Quota, Run report | `runlark-domain` (`state.rs`, `budget.rs`); `runlark-local` (`session_store.rs`, `run_queries/`, `attempt_store.rs`, `question_store.rs`, `reconciliation.rs`); `runlark-cli` (`scheduler.rs`, `repair/`, `worktree.rs`); `Step` пока существует только как неиспользуемый `StepId` (#59); `Quota` — [ADR 0006](adr/0006-agents-over-acp.md), #66, #80                             | Клиент Agents and harnesses через антикоррупционный слой                                                      |
| Review and acceptance        | Decision, Accept, Request changes, Approve plan, Waiting for you, Decision binding, Check, Evidence item, Evidence manifest, Attachment, Publish receipt                                                                                        | `runlark-domain` (`decision.rs`); `runlark-local` (`decision_store.rs`, `cas_store.rs`); `runlark-cli` (`git_pr/`, `verification.rs`); привязка к `Evidence manifest` и отдельный `Publish receipt` — [ADR 0002](adr/0002-tactical-ddd-strangler.md), #56                                                                                                                          | Конформист к Git и GitHub (`git push`, `gh pr create`)                                                        |
| Commands                     | Command, Intent                                                                                                                                                                                                                                 | `runlark-domain` (`command.rs`, `board_command.rs`); `runlark-local` (`repository.rs`, `command_store.rs`, `board_store.rs`, `sync_outbox.rs`); `runlark-cli` (`application/command_flow.rs`, `application/after_commit.rs`, `outbox.rs`)                                                                                                                                          | Общий для всех контекстов; сегодня четыре схемы идемпотентности (#64)                                         |
| Collaboration                | Team (имя в коде `Workspace`), Runner, Lease epoch, Promotion, Offline draft                                                                                                                                                                    | `runlark-domain` (`collaboration.rs`, `sync.rs`); `runlark-local` (`sync_store/`, `draft_store.rs`, `comment_store.rs`); `runlark-cli` (`team_sync.rs`, `runner_agent.rs`); `runlark-server` (не усилен — #41)                                                                                                                                                                     | Published language (`TeamCommand`, snapshot, курсор); локальная сторона — конформист                          |
| Workflows                    | Workflow                                                                                                                                                                                                                                        | `runlark-wasm` (`manifest.rs`, `workflow.rs`, `validator_host.rs`), `wit/`, `workflows/solo-default` (`manifest.json`, `validator.wat`, `validator.wasm`)                                                                                                                                                                                                                          | Слой трансляции `validator_host.rs`                                                                           |
| Agents and harnesses         | Agent, Harness, Actor                                                                                                                                                                                                                           | Сегодня `packages/dsh-plugin` и `runlark-cli` `dsh_events.rs` / `dsh_subscriber.rs` (legacy DSH до #81); решено: ACP-адаптер и общий MCP-сервер ([ADR 0006](adr/0006-agents-over-acp.md), #76, #79)                                                                                                                                                                                | Антикоррупционный слой                                                                                        |
| Protocol (open host service) | Protocol, Client channel                                                                                                                                                                                                                        | Контракт JSON-RPC 2.0 v1 в `runlark-protocol` (`jsonrpc.rs`, `handshake.rs`, `registry.rs`, `schema.rs`, [docs/protocol.md](protocol.md)); транспорт и клиенты сегодня ходят в HTTP REST `runlark-cli` `routes/` и `chat/` (перевод транспорта и методов — [ADR 0001](adr/0001-honest-agent-threat-model.md), [ADR 0005](adr/0005-cli-and-json-rpc-server.md), #69, #70, #72, #73) | Open host service для всех клиентов                                                                           |
| Credentials                  | —                                                                                                                                                                                                                                               | Сегодня токен `Team` лежит открытым текстом в SQLite `team_auth_sessions.bearer_token` (миграция `0005` L107); решено: системный keyring ([ADR 0001](adr/0001-honest-agent-threat-model.md), #104, #106)                                                                                                                                                                           | Поставщик для Collaboration и собственного агента (#40)                                                       |
| UI (client)                  | —                                                                                                                                                                                                                                               | Сегодня `web/` внутри legacy DSH (legacy до #81, `web/` выводится из работы в #103); решено: нативный клиент GPUI ([ADR 0007](adr/0007-native-ui-on-gpui.md), #98)                                                                                                                                                                                                                 | Клиент протокола, конформист                                                                                  |

### Карта контекстов

```mermaid
flowchart LR
    UI["UI (client)"] -->|"Conformist"| Proto["Protocol (open host service)"]
    Proto --> Planning["Work planning"]
    Proto --> Exec["Execution"]
    Proto --> Review["Review and acceptance"]
    Proto --> Collab["Collaboration"]
    Planning -->|"Upstream"| Exec
    Workflows["Workflows"] -->|"Translation layer"| Exec
    Exec -->|"ACL"| Agents["Agents and harnesses"]
    Exec --> Review
    Creds["Credentials"] -->|"Supplier"| Collab
    Creds -->|"Supplier"| Agents
    Commands["Commands (shared)"] --- Planning
    Commands --- Exec
    Commands --- Review
    Commands --- Collab
```

- **Protocol** задаёт единый язык JSON-RPC 2.0 v1 в `runlark-protocol` ([docs/protocol.md](protocol.md)); до подключения сокетного транспорта и методов сценариев ([ADR 0005](adr/0005-cli-and-json-rpc-server.md), #69, #70, #72, #73) клиенты ходят в REST-маршруты и чат-диспетчер.
- **Work planning** передаёт `Task`, версию `Plan` и политики `Project` вниз по потоку в **Execution**;
  оба контекста сейчас делят общие типы в `runlark-domain`.
- **Execution** вызывает **Workflows** через `validator_host.rs` и разговаривает с **Agents and
  harnesses** через антикоррупционный слой (сегодня legacy DSH до #81; целевой адаптер ACP и источник квот аккаунта — [ADR 0006](adr/0006-agents-over-acp.md), #76, #80).
- **Review and acceptance** проверяет `Evidence item` и публикует PR как конформист к Git и GitHub CLI.
- **Collaboration** синхронизирует локальный узел с `runlark-server` через published language
  (`TeamCommand`, snapshot и монотонный курсор), а **Credentials** поставляет учётные данные серверу и
  будущему собственному агенту.

## Компоненты

Список пакетов совпадает с выводом `cargo metadata --no-deps --format-version 1`, плюс `wit/`,
`workflows/`, legacy `packages/dsh-plugin` (до #81) и `web/` (выводится в #103):

| Компонент             | Путь                      | Статус                                         | Назначение                                                                                                                                                                  |
| --------------------- | ------------------------- | ---------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `runlark-domain`      | `crates/runlark-domain`   | текущий (`current`)                            | Чистые доменные типы, ядро `kernel` (`Decider`, `fold`), команды, события, бюджеты и переходы без I/O                                                                       |
| `runlark-local`       | `crates/runlark-local`    | текущий (`current`)                            | Репозитории SQLite, CAS блобов, outbox, проекция доски, проверка миграций, резервные копии и буфер синхронизации                                                            |
| `runlark-protocol`    | `crates/runlark-protocol` | текущий (`current`)                            | DTO JSON-RPC 2.0 v1, автомат рукопожатия (`initialize`), реестр методов, `Secret` и экспорт JSON Schema / TypeScript                                                        |
| `runlark-wasm`        | `crates/runlark-wasm`     | текущий (`current`)                            | Хост Wasmtime, проверка `manifest.json` пакета процесса, привязка SHA-256 дайджеста и валидация WIT                                                                         |
| `runlark-cli`         | `crates/runlark-cli`      | текущий (`current`)                            | Бинарник `runlark`, локальный демон, слой `application`, планировщик слотов, worktrees, приёмка/PR и синхронизация с сервером                                               |
| `runlark-server`      | `crates/runlark-server`   | текущий (`current`, не усилен — #41)           | Self-host сервер совместной работы на Axum и PostgreSQL                                                                                                                     |
| `wit/`                | `wit/`                    | текущий (`current`)                            | Версионированные WIT-контракты пакетов процессов (`runlark-workflow.wit`)                                                                                                   |
| `workflows/`          | `workflows/`              | текущий (`current`)                            | Встроенный пакет процесса `workflows/solo-default` (`manifest.json`, `validator.wat`, `validator.wasm`)                                                                     |
| `packages/dsh-plugin` | `packages/dsh-plugin`     | legacy до #81 (`legacy until #81`)             | Мост, патч контроллера и прокси-маршруты прежнего DeepSeek Harness (legacy DSH, удаляется в #81)                                                                            |
| `web/`                | `web/`                    | выводится из работы в #103 (`retired by #103`) | Веб-интерфейс React/Mantine/Reatom и FEOD-модули A1/A2 (монтировался в legacy DSH до #81; выводится в #103 в пользу GPUI по [ADR 0007](adr/0007-native-ui-on-gpui.md), #98) |

## Тактический DDD и миграция strangler

По [ADR 0002](adr/0002-tactical-ddd-strangler.md) целевая доменная модель строится вокруг чистых decider-агрегатов (`decide` / `evolve`, пригодных для извлечения в Lean 4 через Aeneas по [ADR 0009](adr/0009-deciders-are-proved-in-lean.md), #133), репозиториев с `expected_revision`,
одного application service на сценарий (#70) и process managers (admission, конвейер процесса и sync):

- **Кандидаты в агрегаты:** `Project`, `Task` (вместе с `Plan`), `Session`, `Run` (вместе с `Attempt` и
  `Question`), `Decision`, `Team` (в коде `Workspace`), `Runner`, `Offline draft`.
- **Транзакции, которые сегодня пишут несколько кандидатов сразу:**
  - `CommandStore::persist_command_and_transition` и `LocalStore::apply_runtime_event` в одной
    SQLite-транзакции `IMMEDIATE` обновляют `sessions`, `runs`, `tasks`, `commands`, `questions` и
    `events`.
  - `RunQueries::enqueue_task_run` одновременно пишет `tasks`, `sessions`, `runs`, `commands` и `events`.
  - `BoardStore::apply_board_command` в одной транзакции пишет `board_commands`, целевые таблицы
    (`projects`, `tasks`, `runs`, `attempts`, `decisions`, `run_artifacts`) и `events` (за исключением мигрированного обновления `Plan`).
  - `SyncStore::apply_snapshot_atomic`, `apply_events_batch_atomic` и `promote_project_to_team_atomic`
    атомарно перезаписывают таблицы `Team`, `Project`, `Task`, `Run`, `Attempt`, `Decision` и
    `Offline draft`.
- **Строительные блоки в коде и мигрированные сценарии:**
  - **Decider kernel** (`crates/runlark-domain/src/kernel/`, компонент `runlark-domain-kernel`) — `Decider` (`initial_state`, `decide`, `evolve`) и `fold` в подмножестве Rust для Charon/Aeneas (`just lint-kernel`).
  - **Repository** (`crates/runlark-local/src/repository.rs`) — `Repository<D>` с `Loaded<S>` и типизированным `StorageError::RevisionMismatch { expected, actual }`.
  - **Application service** (`crates/runlark-cli/src/application/`, компонент `runlark-cli-application`) — синхронный `command_flow::execute` в одной `IMMEDIATE`-транзакции и единая рассылка `AfterCommit::committed`, с переводом `AppError` в HTTP только в `routes/error.rs`.
  - **Process managers** (`crates/runlark-cli/src/process/<name>.rs`, по мере появления реакций между агрегатами в #59).
  - **Мигрировано сейчас:** solo-обновление `Plan` задачи (`POST /api/v1/tasks/{id}/plan` и чат `/plan`) работает через `PlanDecider`, `TaskPlanRepository` и `application::work_planning::update_plan`; следующие миграции — приёмка (#32) и `Run` (#33).

## Протокол и точки входа

- **Сегодня:** контракт JSON-RPC 2.0 v1, автомат рукопожатия и экспорт схем определены в `crates/runlark-protocol` ([docs/protocol.md](protocol.md)), но транспорт пока остаётся HTTP REST на loopback (`crates/runlark-cli/src/routes/`, усилен в #46, удаляется в #73) и парсер slash-команд (`crates/runlark-cli/src/chat/`), к которым обращаются CLI и веб-прокси (legacy DSH до #81).
- **Решено:** сервер обслуживает протокол JSON-RPC 2.0 по пользовательскому Unix-сокету и `--stdio`, экспонирует все сценарии через application services и переводит CLI на протокол ([ADR 0005](adr/0005-cli-and-json-rpc-server.md), #69, #70, #71, #72).
- **Текущий факт о слое команд:** на `application` переведён пока только сценарий обновления `Plan`; для остальных маршрутов в `crates/runlark-cli` сохраняются отдельные копии последовательности после commit (между `routes/`, `chat/`, `scheduler.rs` и legacy `dsh_events.rs` до #81) и четыре отдельные схемы идемпотентности (`commands`, `board_commands`, `sync_outbox` и серверная таблица команд). Цель — одно правило идемпотентности с повтором исходного ответа (#64) и один application service на каждый сценарий ([ADR 0002](adr/0002-tactical-ddd-strangler.md), #70).

## Инварианты, выполняющиеся сегодня

- `runlark-domain` не содержит ввода-вывода, SQL, HTTP или асинхронного рантайма; ядро `kernel` проверяется `just lint-kernel`, а архитектурные границы — `easement check --require-evidence` по `easement.yml`.
- Каждое локальное соединение SQLite открывается с `PRAGMA synchronous = FULL`, `foreign_keys = ON` и `busy_timeout = 5000` (`journal_mode = WAL` для файловых баз), поэтому намерение и доменные события фиксируются на диске внутри транзакции `IMMEDIATE` до отправки внешнего эффекта.
- При запуске `runlark-local` без записи проверяет строгий префикс и SHA-256 контрольные суммы применённых миграций `schema_migrations`, а перед применением ожидающих миграций к существующей базе сохраняет и проверяет (`PRAGMA integrity_check`) резервную копию `VACUUM INTO` в `<data_dir>/backups/` (`0700`/`0600`, три новейшие копии).
- Повтор команды с тем же `CommandId` и изменённым телом отклоняется как конфликт `409`, а не порождает новый эффект.
- Неизвестный исход доставки или стоимости (`Unknown`) сохраняется явно до сверки (`Reconciliation`) и не превращается в ноль или успех; `Cancel requested` не переходит в `Stopped` по таймеру.
- Каждый активный локальный `Run` исполняется в собственном `Worktree`, а `Scheduler` ограничивает число одновременных слотов.
- Валидатор пакета процесса в `runlark-wasm` проверяет `manifest.json` и SHA-256 дайджест `.wasm` и исполняется с лимитами fuel и памяти без сетевых и файловых полномочий.
- Прежний локальный REST-демон принимает только loopback `--host`, loopback `Host` и `POST` с `Content-Type: application/json` без разрешающего CORS ([ADR 0001](adr/0001-honest-agent-threat-model.md), #46, до удаления REST в #73).
