# Архитектура Runlark

Этот документ описывает `main` на коммите слияния; у каждого решённого, но ещё не построенного пункта
указаны ADR и номер задачи, а у выводимых компонентов — задача их удаления. Термины предметной области
определены в [GLOSSARY.md](../GLOSSARY.md).

## Ограниченные контексты

| Контекст                     | Владеет (термины глоссария)                                                                                                                                                                                                                     | Код сегодня                                                                                                                                                                                                                                                                                                                                            | Отношение                                                                                                     |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| Work planning                | Task, Quick fix, Plan, Project, Column                                                                                                                                                                                                          | `runlark-domain` (`task.rs`, `project.rs`); `runlark-local` (`task_store.rs`, `project_store.rs`, `board_projection.rs`)                                                                                                                                                                                                                               | Вверх по потоку от Execution; вычисляемые `Column` — [ADR 0008](adr/0008-board-columns-are-computed.md), #101 |
| Execution                    | Run, Stage, Step, Session, Attempt, Repair, Question, Waiting for answer, Waiting for acceptance, Slot, Queue, Admission, Worktree, Cancel requested, Stopped, Interrupted, Unknown, Reconciliation, Quarantined run, Budget, Quota, Run report | `runlark-domain` (`state.rs`, `budget.rs`); `runlark-local` (`session_store.rs`, `run_queries/`, `attempt_store.rs`, `question_store.rs`, `reconciliation.rs`); `runlark-cli` (`scheduler.rs`, `repair/`, `worktree.rs`); `Step` пока существует только как неиспользуемый `StepId` (#59); `Quota` — [ADR 0006](adr/0006-agents-over-acp.md), #66, #80 | Клиент Agents and harnesses через антикоррупционный слой                                                      |
| Review and acceptance        | Decision, Accept, Request changes, Approve plan, Waiting for you, Decision binding, Check, Evidence item, Evidence manifest, Attachment, Publish receipt                                                                                        | `runlark-domain` (`decision.rs`); `runlark-local` (`decision_store.rs`, `cas_store.rs`); `runlark-cli` (`git_pr/`, `verification.rs`); привязка к `Evidence manifest` и отдельный `Publish receipt` — [ADR 0002](adr/0002-tactical-ddd-strangler.md), #56                                                                                              | Конформист к Git и GitHub (`git push`, `gh pr create`)                                                        |
| Commands                     | Command, Intent                                                                                                                                                                                                                                 | `runlark-domain` (`command.rs`, `board_command.rs`); `runlark-local` (`command_store.rs`, `board_store.rs`, `sync_outbox.rs`); `runlark-cli` (`outbox.rs`)                                                                                                                                                                                             | Общий для всех контекстов; сегодня четыре схемы идемпотентности (#64)                                         |
| Collaboration                | Team (имя в коде `Workspace`), Runner, Lease epoch, Promotion, Offline draft                                                                                                                                                                    | `runlark-domain` (`collaboration.rs`, `sync.rs`); `runlark-local` (`sync_store/`, `draft_store.rs`, `comment_store.rs`); `runlark-cli` (`team_sync.rs`, `runner_agent.rs`); `runlark-server` (не усилен — #41)                                                                                                                                         | Published language (`TeamCommand`, snapshot, курсор); локальная сторона — конформист                          |
| Workflows                    | Workflow                                                                                                                                                                                                                                        | `runlark-wasm` (`manifest.rs`, `workflow.rs`, `validator_host.rs`), `wit/`, `workflows/solo-default` (`manifest.json`, `validator.wasm`)                                                                                                                                                                                                               | Слой трансляции `validator_host.rs`                                                                           |
| Agents and harnesses         | Agent, Harness, Actor                                                                                                                                                                                                                           | Сегодня `packages/dsh-plugin` и `runlark-cli` `dsh_events.rs` / `dsh_subscriber.rs` (legacy DSH до #81); решено: ACP-адаптер и общий MCP-сервер ([ADR 0006](adr/0006-agents-over-acp.md), #76, #79)                                                                                                                                                    | Антикоррупционный слой                                                                                        |
| Protocol (open host service) | Client channel                                                                                                                                                                                                                                  | Сегодня HTTP REST в `runlark-cli` `routes/` и чат-диспетчер `chat/` (удаляется в #73); решено: JSON-RPC 2.0 в `runlark-protocol` и каналы `Client channel` ([ADR 0001](adr/0001-honest-agent-threat-model.md), [ADR 0005](adr/0005-cli-and-json-rpc-server.md), #68, #69)                                                                              | Open host service для всех клиентов                                                                           |
| Credentials                  | —                                                                                                                                                                                                                                               | Сегодня токен `Team` лежит открытым текстом в SQLite `team_auth_sessions.bearer_token` (миграция `0005` L107); решено: системный keyring ([ADR 0001](adr/0001-honest-agent-threat-model.md), #104, #106)                                                                                                                                               | Поставщик для Collaboration и собственного агента (#40)                                                       |
| UI (client)                  | —                                                                                                                                                                                                                                               | Сегодня `web/` внутри legacy DSH (legacy до #81, `web/` выводится из работы в #103); решено: нативный клиент GPUI ([ADR 0007](adr/0007-native-ui-on-gpui.md), #98)                                                                                                                                                                                     | Клиент протокола, конформист                                                                                  |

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

- **Protocol** открывает единый вход для CLI и графического клиента; до появления `runlark-protocol`
  ([ADR 0005](adr/0005-cli-and-json-rpc-server.md), #68) клиенты ходят в REST-маршруты и чат-диспетчер.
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

| Компонент             | Путь                    | Статус                                         | Назначение                                                                                                                                                                  |
| --------------------- | ----------------------- | ---------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `runlark-domain`      | `crates/runlark-domain` | текущий (`current`)                            | Чистые доменные типы, команды, события, бюджеты и переходы без I/O                                                                                                          |
| `runlark-local`       | `crates/runlark-local`  | текущий (`current`)                            | Хранилище SQLite, CAS блобов, outbox, проекция доски, сверка и локальный буфер синхронизации                                                                                |
| `runlark-wasm`        | `crates/runlark-wasm`   | текущий (`current`)                            | Хост Wasmtime, проверка `manifest.json` пакета процесса, привязка SHA-256 дайджеста и валидация WIT                                                                         |
| `runlark-cli`         | `crates/runlark-cli`    | текущий (`current`)                            | Бинарник `runlark`, локальный демон, планировщик слотов, worktrees, приёмка/PR и синхронизация с сервером                                                                   |
| `runlark-server`      | `crates/runlark-server` | текущий (`current`, не усилен — #41)           | Self-host сервер совместной работы на Axum и PostgreSQL                                                                                                                     |
| `wit/`                | `wit/`                  | текущий (`current`)                            | Версионированные WIT-контракты пакетов процессов (`runlark-workflow.wit`)                                                                                                   |
| `workflows/`          | `workflows/`            | текущий (`current`)                            | Встроенный пакет процесса `workflows/solo-default` (`manifest.json`, `validator.wat`, `validator.wasm`)                                                                     |
| `packages/dsh-plugin` | `packages/dsh-plugin`   | legacy до #81 (`legacy until #81`)             | Мост, патч контроллера и прокси-маршруты прежнего DeepSeek Harness (legacy DSH, удаляется в #81)                                                                            |
| `web/`                | `web/`                  | выводится из работы в #103 (`retired by #103`) | Веб-интерфейс React/Mantine/Reatom и FEOD-модули A1/A2 (монтировался в legacy DSH до #81; выводится в #103 в пользу GPUI по [ADR 0007](adr/0007-native-ui-on-gpui.md), #98) |

## Тактический DDD и миграция strangler

По [ADR 0002](adr/0002-tactical-ddd-strangler.md) целевая доменная модель строится вокруг чистых decider-агрегатов (`decide` / `evolve`, пригодных для извлечения в Lean 4 через Aeneas по [ADR 0009](adr/0009-deciders-are-proved-in-lean.md), #51, #133), репозиториев с `expected_revision`,
одного application service на сценарий (#70) и process managers (admission, конвейер процесса и sync):

- **Кандидаты в агрегаты:** `Project`, `Task` (вместе с `Plan`), `Session`, `Run` (вместе с `Attempt` и
  `Question`), `Decision`, `Team` (в коде `Workspace`), `Runner`, `Offline draft`.
- **Транзакции, которые сегодня пишут несколько кандидатов сразу:**
  - `CommandStore::persist_command_and_transition` и `LocalStore::apply_runtime_event` в одной
    SQLite-транзакции `IMMEDIATE` обновляют `sessions`, `runs`, `tasks`, `commands`, `questions` и
    `events`.
  - `RunQueries::enqueue_task_run` одновременно пишет `tasks`, `sessions`, `runs`, `commands` и `events`.
  - `BoardStore::apply_board_command` в одной транзакции пишет `board_commands`, целевые таблицы
    (`projects`, `tasks`, `runs`, `attempts`, `decisions`, `run_artifacts`) и `events`.
  - `SyncStore::apply_snapshot_atomic`, `apply_events_batch_atomic` и `promote_project_to_team_atomic`
    атомарно перезаписывают таблицы `Team`, `Project`, `Task`, `Run`, `Attempt`, `Decision` и
    `Offline draft`.
- **Строительные блоки на момент слияния:** ядро decider ([ADR 0002](adr/0002-tactical-ddd-strangler.md), #51), типаж репозитория и слой application service в
  коде ещё не введены; ни один агрегат пока не переведён на них (пилот — обновление `Plan` в #51,
  затем приёмка в #32 и `Run` в #33).

## Протокол и точки входа

- **Сегодня:** CLI, веб-прокси (legacy DSH до #81) и чат обращаются к локальному демону по HTTP REST на
  loopback (`crates/runlark-cli/src/routes/`, усилен в #46, удаляется в #73) и через парсер slash-команд
  (`crates/runlark-cli/src/chat/`).
- **Решено:** демон становится сервером JSON-RPC 2.0 с крейтом `runlark-protocol`, автогенерацией JSON Schema / TypeScript и транспортом по пользовательскому Unix-сокету и `--stdio` ([ADR 0005](adr/0005-cli-and-json-rpc-server.md), #68, #69, #72).
- **Текущий факт о слое команд:** единого входного command layer сейчас нет — в `crates/runlark-cli`
  находятся шесть отдельных копий последовательности после commit (между `routes/`, `chat/`,
  `scheduler.rs` и legacy `dsh_events.rs` до #81) и четыре отдельные схемы идемпотентности (`commands`,
  `board_commands`, `sync_outbox` и серверная таблица команд). Цель — одно правило идемпотентности с
  повтором исходного ответа (#64) и один application service на каждый сценарий
  ([ADR 0002](adr/0002-tactical-ddd-strangler.md), #70).

## Инварианты, выполняющиеся сегодня

- `runlark-domain` не содержит ввода-вывода, SQL, HTTP или асинхронного рантайма; архитектурные границы
  проверяются `easement check --require-evidence` по `easement.yml`.
- Локальные переходы в `runlark-local` фиксируют намерение и доменные события в SQLite внутри транзакции
  `IMMEDIATE` до отправки внешнего эффекта (режим синхронной долговечности SQLite до эффекта усиливается в
  #65).
- Повтор команды с тем же `CommandId` и изменённым телом в существующих хранилищах отклоняется как
  конфликт `409`, а не порождает новый эффект.
- Неизвестный исход доставки или стоимости (`Unknown`) сохраняется явно до сверки (`Reconciliation`) и не
  превращается в ноль или успех; `Cancel requested` не переходит в `Stopped` по таймеру.
- Каждый активный локальный `Run` исполняется в собственном `Worktree`, а `Scheduler` ограничивает число
  одновременных слотов.
- Валидатор пакета процесса в `runlark-wasm` проверяет `manifest.json` и SHA-256 дайджест `.wasm` и
  исполняется с лимитами fuel и памяти без сетевых и файловых полномочий.
- Прежний локальный REST-демон принимает только loopback `--host`, loopback `Host` и `POST` с
  `Content-Type: application/json` без разрешающего CORS ([ADR 0001](adr/0001-honest-agent-threat-model.md),
  #46, до удаления REST в #73).
