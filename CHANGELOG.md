# Changelog

## Unreleased

- Deps: обновлены `wasmtime` до LTS `48.0.12` (RUSTSEC-2026-0633..0643, 0646..0648) и `serde_json` до `1.0.157` (RUSTSEC-2026-0649, 0650, 0659).

## 0.1.0 — 2026-12-02

- Docs (#50): документация (`README.md`, `AGENTS.md`, `PRODUCT.md`, `docs/{architecture,development,gates}.md`, `ROADMAP.md`, `.agents/skills/runlark-workflows/SKILL.md`) переписана вокруг 10 ограниченных контекстов `GLOSSARY.md` и решений `docs/adr/0001`–`0009`; удалены устаревшие планы эпохи legacy DSH (#81) — последние версии сохранены в истории: [docs/new-plan.md](https://github.com/runlark/runlark/blob/1fcb63cc988aaede36ac189cbd64e8a0f183b05c/docs/new-plan.md) и [docs/dsh-spike.md](https://github.com/runlark/runlark/blob/1fcb63cc988aaede36ac189cbd64e8a0f183b05c/docs/dsh-spike.md).
- Protocol (#68): добавлен крейт `runlark-protocol` с конвертом JSON-RPC 2.0 v1, конечным автоматом рукопожатия (`initialize`/`initialized`), реестром методов, моделью ошибок, типом `Secret`, экспортом JSON Schema и TypeScript (`just protocol-schema`), проверками `schema_drift`/`naming`/`roundtrip` и документацией `docs/protocol.md`.
- DDD kernel (#51, ADR 0002/0009): добавлены чистый модуль `runlark-domain::kernel` (`Decider`, `fold`, `PlanDecider`) с проверкой Aeneas-подмножества (`just lint-kernel`), порт `Repository<D>` и `TaskPlanRepository` с типизированным `StorageError::RevisionMismatch`, слой `runlark-cli::application` (`command_flow::execute`, `AfterCommit`, `AppError`, `work_planning::update_plan`) и границы `easement` (`runlark-domain-kernel`, `runlark-cli-application`); solo-обновление плана задачи в HTTP и чате переведено на новый контур со старой идемпотентностью `board_commands` и live-уведомлением подписчиков, устаревшие `update_task_plan` и `BoardStore::exec_update_plan` удалены.
- SQLite (#67): `schema_migrations` проверяет строгий префикс версий и SHA-256 контрольные суммы SQL без записи при отказе (`SchemaFromNewerBuild`, `SchemaMigrationChanged`, `SchemaMigrationsOutOfOrder`), дозаполняет суммы версий 1–5 и перед миграцией существующей базы сохраняет проверенную (`PRAGMA integrity_check`) резервную копию `VACUUM INTO` в `<data_dir>/backups/` (`0700`/`0600`, с хранением трёх новейших копий); добавлена заполненная фикстура схемы v5 и правила миграций в `docs/development.md`.
- CLI (#74): все подкоманды `runlark` пишут журнал только в `stderr`, оставляя `stdout` для вывода команд и фреймов протокола; `runlark daemon` по умолчанию показывает `info` и выше, остальные подкоманды — `warn`, с переопределением через `RUST_LOG` и отключением ANSI вне терминала.
- SQLite (#65): каждое локальное соединение открывается с `PRAGMA synchronous = FULL`, чтобы записанные намерения (intents) переживали сбой ОС или потерю питания до запуска внешних эффектов.
- CI (#48): добавлен офлайн-гейт `scripts/rust-pins.mjs` в `just lint-fast` (а значит, `just lint` и `just check`, плюс тесты фикстур `scripts/rust-pins.test.mjs` в `just test`), требующий точных версий `=x.y.z` в `[workspace.dependencies]`, наследования `.workspace = true` (включая `dev-`/`build-`/`target.*`) и 40-символьного lowercase hex `rev` (без `branch` и `tag`) для git-зависимостей.
- Docs (#47): добавлены `SECURITY.md`, `CONTRIBUTING.md`, формы задач `.github/ISSUE_TEMPLATE/{config,task,bug,dogfooding-incident}.yml` (с отключением пустых issue и ссылкой на закрытое сообщение об уязвимости) и раздел `Acceptance Criteria` + `Closes #` в `.github/pull_request_template.md`.
- CI (#90): удалены дубли `lint-wasm`/`lint-ts` и лишние npm-скрипты; `pre-commit` переведён на офлайн `just lint-fast`.
- CI (#89): добавлен `Swatinem/rust-cache`, снят `CARGO_BUILD_JOBS=1`, объединён `cargo test` и убран второй запуск `cargo clippy`.
- Legacy REST-демон больше не отвечает браузерам чужих сайтов (ADR 0001, до удаления REST в #73): убран permissive CORS, запрос с не-loopback `Host` получает `403 forbidden_host`, POST без `Content-Type: application/json` получает `415 json_body_required` до запуска обработчика, а `runlark daemon --host` принимает только `127.0.0.1`/другой loopback IP, `::1` или `localhost` и иначе завершается ошибкой до создания каталога данных. Клиент доски DSH-плагина отправляет `{}` в POST без тела.
- Dependabot больше не предлагает мажорные обновления React и Mantine: `web/` удаляется вместе с DeepSeek Harness, миграция была бы выброшенной работой.
- Проект распространяется под лицензией Apache License 2.0: добавлен `LICENSE`, поле `license` в `package.json` и `packages/dsh-plugin/package.json`, обновлены README и `docs/development.md`.

- Обновлён `url` до `2.5.9` (вместе с требуемым им `form_urlencoded` `1.2.3`) в `Cargo.lock` для закрытия advisory `RUSTSEC-2026-0592`.
- Обновлены все зависимости и Rust crates закреплены точными версиями `=x.y.z`:
  - Rust: `reqwest` `0.13` (явно `native-tls` вместо нового default rustls/aws-lc-rs, плюс feature `query`), `tokio-tungstenite` `0.30`, `tower-http` `0.7`, `sha2` `0.11`, `wit-parser`/`wit-component` `0.263`, `wat` `1.263`, `wasmtime` LTS `48.0.10`, остальные crates до последних patch/minor; удалены неиспользуемые workspace-зависимости `chrono` и `tower`.
  - `runlark-wasm` адаптирован к API `wit-parser`/`wit-component` `0.263` (сохраняется рендер ошибок WIT с позицией в исходнике); `workflows/solo-default/validator.wasm` пересобран из `validator.wat` новым encoder и digest в `manifest.json` обновлён.
  - npm devDependencies обновлены в пределах текущих major (`oxfmt` `0.80.0`, `oxlint` `1.95.0`, `markdownlint-cli2` `0.24.2`, `@types/react` `18.3.31`) и транзитивные пакеты в `package-lock.json`; `@deepseek-ai/*` остаются `0.2.2-rc.3` из-за патча контроллера в `packages/dsh-plugin/patches`.
  - GitHub Actions: `jdx/mise-action` `v5.3.0` (SHA pin; версия mise и её sha256 без изменений); `actions/checkout` `v7.0.1` и `actions/upload-artifact` `v7.0.2` уже последние.
- Добавлены словарь предметной области `GLOSSARY.md` и решения `docs/adr/0001`–`0009`: модель угроз «честный агент», тактический DDD через strangler, сначала доска, сначала open source с self-host, CLI и JSON-RPC-сервер без DeepSeek Harness, агенты через ACP с отдельным источником квоты, нативный UI на GPUI, вычисляемые колонки доски, decider'ы, пригодные для доказательства в Lean. Это решения направления; код ещё не приведён к ним.
- Dependabot больше не предлагает обновления пакетов `@deepseek-ai/*`: DeepSeek Harness удаляется, а его закреплённый патч ломается при каждом обновлении.

- Завершён этап A2 (командная работа 2–4 человек — PR 3: Team UI, verified CAS, mobile acceptance и сквозной E2E smoke):
  - В `web/src` добавлен FEOD-модуль `modules/team-collab` (Reatom v1001, RU/EN i18n и presentational-адаптеры по `web/DESIGN.md`): подключения к серверу, роли участников, приглашения, `solo -> team` promotion с блокировкой при активных runs, отображение владельца `(runner_id, lease_epoch)` без авто-takeover, `cancel-unreachable`, append-only комментарии, offline-черновики, индикация offline / `409` / reconnect, SHA-256 проверка CAS-артефактов и mobile acceptance (`< 48em`).
  - В `runlark-server`, `runlark-cli` и `packages/dsh-plugin` добавлены `GET /api/v1/workspaces/{wid}/invitations` (без `token_hash`), прокси `GET /api/runlark/artifacts/:digest` с `X-Runlark-Sha256-Verified`, fallback diff на CAS и проброс `server_code` при `409 team_conflict`.
  - Добавлены UI-тесты (`scripts/ui-team.test.mjs`) и многопроцессный A2 E2E smoke (`scripts/smoke-a2.mjs` с реальным PostgreSQL, 2 демонами/раннерами, DSH-прокси и UI); обновлены `wasmtime` до LTS `48.0.9` и Rust до `1.95.0` (`RUSTSEC-2026-0567`, `RUSTSEC-2026-0573`).

- Реализована клиентская синхронизация, offline gate, runner-агент и CLI/DSH-прокси A2 (PR 2):
  - В `crates/runlark-local` добавлена миграция `0005_a2_collaboration_sync.sql`, хранилища синхронизации/комментариев/черновиков/авторизации и атомарные `apply_snapshot_atomic`, `apply_events_batch_atomic` (`cursor_seq`) и `promote_project_to_team_atomic` внутри `with_immediate_tx`.
  - В `crates/runlark-cli` добавлены `TeamSyncWorker` (snapshot/tail, flush `sync_outbox`, фиксация конфликтов `409`, двусторонняя синхронизация CAS с SHA-256) и `RunnerAgentWorker` (heartbeat, строгое fencing по `(runner_id, lease_epoch)`, буферизация и replay событий).
  - Для `TeamManaged`-проектов включён offline gate (`503 team_server_offline` вместо локальной записи командных переходов в офлайне; черновики сохраняются как `OfflineDraft`), добавлены маршруты `/api/v1/team/*`, `/api/v1/tasks/{id}/comments`, CLI-подкоманды (`team`, `runner`, `task comment`, `project promote-team`) и DSH-прокси.

- Реализован сервер совместной работы `crates/runlark-server` и доменный фундамент A2:
  - В `runlark-domain` добавлены чистые контракты collaboration/sync (`Workspace`, `WorkspaceRole`, `WorkspaceInvitation`, `RunnerRegistration`, `RunOwnership`, `TeamCommand`, `WorkspaceSnapshot`, `WorkspaceEventEnvelope`, `TaskComment`, `OfflineDraft`).
  - Добавлен `crates/runlark-server` (Axum + PostgreSQL, `0001_initial_team.sql`, SHA-256 bearer auth и RBAC, приглашения, `solo -> team` ack без активных runs, назначение одного runner с `lease_epoch` без авто-takeover, `REPEATABLE READ` `snapshot + cursor_seq`, дедупликация по `command_id` и `expected_revision`, `CancelRun`, append-only комментарии, привязанные решения и CAS с проверкой SHA-256) и интеграционные тесты на реальном PostgreSQL.
- Реализован фундамент и сквозной вертикальный срез A1 (solo alpha):
  - Расширены `runlark-domain` и `runlark-local` (`0004_a1_board_and_history.sql`, `Project`, `Task`, `Attempt`, `Decision`, `BudgetPolicy`, `CostSummary`, `BoardCommand`, `ArtifactCasStore`, `BoardProjection`, FIFO-очередь и recovery).
  - Добавлены `crates/runlark-wasm`, `wit/runlark-workflow.wit` и пакет `workflows/solo-default` (manifest, стадии, WASM-валидатор с digest pinning и ограничениями fuel/memory).
  - Реализованы 2-слотовый `Scheduler` с отдельными git worktrees, ограниченный repair loop с бюджетами и `UnknownCost`, привязанная приёмка и создание PR, чат-команды, CLI и HTTP `/api/v1/*`, DSH-мост (`UsageBridge`, `Runlark Board`), канбан-доска и экран задачи в `web/` (RU/EN, desktop/mobile, a11y) и `scripts/smoke-a1.mjs`.
- Завершён этап A0: управляемая DSH-сессия и локальный durable run.
- Реализован durable command layer и outbox-диспетчер (`crates/runlark-cli`, `crates/runlark-local`): атомарное сохранение намерения в SQLite до внешнего эффекта (`pending -> dispatched -> acked | failed`), ретраи со сбросом `error_message`, сохранение `unknown` (504/таймаут) до сверки, идемпотентность и 409 при конфликте payload или `expected_revision`.
- Реализовано управление изолированными git worktrees (`$WORKSPACE/.runlark/worktrees/<run_id>`) и CWD confinement для запускаемых сессий.
- Подготовлен патч перехватчика команд для `@deepseek-ai/dsh-api-session-controller@0.2.2-rc.3` (`SessionCommandInterceptor`), host bridge с динамической синхронизацией ревизий, HTTP-маршруты `/api/runlark/*`, `DshSubscriber` для подписки на `session/follow` (`/api/remote.mux`) и сверка `turn/start` / `turn/end` (включая crash-repair `interrupted` и `CancelRequested -> Stopped`).
- Реализована сквозная обработка человеческих вопросов `WaitingForApproval` (`ask_user_question`): сохранение в SQLite, выживание после раздельных рестартов Rust-демона и DSH, автооткрытие вкладки и восстановление карточки вопроса в DSH UI, а также продолжение run после ответа.
- Построен и подключён frontend DSH UI-карточки по правилам FEOD, Mantine и Impeccable (`web/src`, `packages/dsh-plugin/src/ui`), а также расширен A0 failure-path smoke (`scripts/smoke.mjs` и `scripts/smoke-dsh-e2e.mjs` с реальным `dsh 0.2.2-rc.3`).
- Зафиксирован DSH spike (`deepseek-ai/deepseek-harness`, `dsh-v0.2.2-rc.3`) и спецификация перехватчика команд (`docs/dsh-spike.md`).
- Подключены архитектурные границы `easement.yml` (`--require-evidence`), реальные Rust/TS/SQLite/process-smoke гейты и вертикальный срез A0 (`runlark-domain`, `runlark-local`, `runlark-cli`, `packages/dsh-plugin`).
- Для организации runlark настроен отдельный приватный Sych App; current-head waiter ожидает `runlark-sych-reviewer[bot]`.
- Новый репозиторий публичный; CI и ожидание Sych перенесены на GitHub-hosted `ubuntu-24.04`.
- Git hook tests используют project-local mise pins и пустой global config на чистых hosted runners.
- Conventional Commits обязательны: commit-msg проверяет сообщение, pre-push проверяет все новые коммиты перед полным `just check`.
- Целевой GitHub-репозиторий нового проекта: `runlark/runlark`, отдельно от legacy `bondiano/runlark`.
- Новый local-first Runlark: DSH UI/runtime + Rust CLI/daemon + SQLite + WASM; optional collaboration.
- Сохранены исходный план, визуальный контракт и development/review guidance legacy.
- Инициализированы реальные bootstrap checks, security, tracked hooks и current-head Sych workflow.
- Продуктовые исходники требуют одновременного подключения compiler/architecture/test/smoke gates.
