# Гейты разработки

Разработка Runlark проверяется единым строгим гейтом независимо от того, какие проверки объявляет
отдельный пакет `Workflow` внутри продукта.

## Исполняется сейчас

`mise exec -- just check` — единый локальный, `pre-push` и CI-гейт (`check: lint test docs smoke`),
включающий ровно следующие рецепты из `justfile`:

- `lint` (`lint-fast`, `lint-arch`, `lint-rust`, `lint-ui`, `security`):
  - `lint-fast` (также исполняется в `pre-commit` без сети):
    - `lint-scope`: `scripts/bootstrap-scope.mjs` блокирует неподключённые языки исходников (переводится
      на явный список языков при выводе фронтенд-гейтов в #92).
    - `lint-size`: `scripts/file-limit.mjs` удерживает каждый рукописный файл в индексе Git в пределах
      20 000 байт без долгового baseline.
    - `lint-kernel`: `scripts/kernel-subset.mjs` проверяет подмножество Rust для decider-ядра `crates/runlark-domain/src/kernel/**` ([ADR 0009](adr/0009-deciders-are-proved-in-lean.md)).
    - `lint-files`: `oxfmt --check`, `markdownlint-cli2`, `taplo fmt --check`, `editorconfig-checker`,
      `shfmt`, `shellcheck`, `actionlint`, `zizmor --offline --pedantic`, `typos`,
      `just --fmt --check --unstable` и офлайн-проверка ссылок и якорей `lychee --offline --include-fragments`.
    - `lint-skills`: проверка синтаксиса скриптов в `.agents/skills/{impeccable,feod}`.
    - плюс `scripts/rust-pins.mjs` (точные версии `=x.y.z`, наследование `.workspace = true` включая `dev-`/`build-`/`target.*` и 40-hex `rev` без `branch`/`tag` у git-зависимостей Rust), `cargo fmt --all --check` и `gitleaks dir . --redact --no-banner`.
  - `lint-arch`: `easement check --require-evidence` по `easement.yml`.
  - `lint-rust`: один прогон `cargo clippy --workspace --all-targets --all-features --message-format=json -- -D warnings`
    с записью в `.reports/clippy.json`, `cargo machete` и `cargo deny check`.
  - `lint-ui`: `scripts/lint-ui.mjs` — строгий TypeScript (включая сгенерированные типы `crates/runlark-protocol/schema/ts` из [docs/protocol.md](protocol.md)), Oxlint (React hooks, a11y, FEOD) и Impeccable
    detect для выводимого `web/` (#103) и legacy DSH-плагина (до #81).
  - `security`: `scripts/npm-audit.mjs` (`npm audit` уровня low и выше).
- `test`: поведенческие тесты `scripts/*.test.mjs`, тесты legacy DSH-плагина `packages/dsh-plugin/test/*.test.ts` (до #81) и `cargo test --workspace --all-targets --all-features` поверх реального PostgreSQL (`scripts/with-test-postgres.mjs`), включая проверку отсутствия дрейфа схем `runlark-protocol` (`schema_drift`, `naming`, `roundtrip`), тесты SQLite и WASM-валидатора `manifest.json` / WIT.
- `docs`: `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features`.
- `smoke`: `node scripts/with-test-postgres.mjs node scripts/smoke.mjs` — сквозной многопроцессный прогон
  демона, SQLite, PostgreSQL-сервера `runlark-server` и прежнего UI/моста (заменяется smoke-проверками
  протокола и ACP по [ADR 0005](adr/0005-cli-and-json-rpc-server.md) и [ADR 0006](adr/0006-agents-over-acp.md) в #78, #81, #93 и #103).

Хуки `.githooks` включаются через `scripts/setup`: `pre-commit` запускает `just lint-fast`, `commit-msg`
требует [Conventional Commits](development.md#conventional-commits), а `pre-push` очищает экспортированные
переменные Git, проверяет сообщения всех новых неопубликованных коммитов в каждом отправляемом ref (перед
отправкой новой ветки нужен `git fetch origin`) и запускает полный `just check`. Изменение политик не
заменяет исправление обнаруженного дефекта.

## Ещё не подключено

Следующие проверки запланированы решениями перезапуска, но ещё не входят в `just check`:

- **Совместимость протокола между релизами:** проверка аддитивности изменений `crates/runlark-protocol/schema/` относительно последнего тега релиза ([ADR 0005](adr/0005-cli-and-json-rpc-server.md), #96).
- **Профили и проверки песочницы (`Sandbox`):** обязательные проверки изоляции команд, файловой системы и
  сетевого egress для `Harness` и `Check`, а также air-gapped проверки Containerfile
  ([ADR 0001](adr/0001-honest-agent-threat-model.md), #44, #131, #132, #156).
- **Формальные доказательства decider-ядра:** извлечение decider-функций в Lean 4 через Aeneas с доказательством трёх инвариантов (#133) и мутационная проверка доказательств (#134) ([ADR 0009](adr/0009-deciders-are-proved-in-lean.md)).

## GitHub и Sych

`CI / check` и `Sych / sych` работают на стандартных GitHub-hosted `ubuntu-24.04`.
Репозиторий `runlark/runlark` публичный; CI не требует личных self-hosted runners или ARC-регистрации.
Actions закреплены по SHA; права workflow — только на чтение; `actions/checkout` не сохраняет учётные
данные; `pull_request_target` не используется. CI и ожидание Sych — отдельные workflows.

`scripts/ci-check` инициализирует пустой `.reports/clippy.json` до запуска `just check` (чтобы падение
раннего шага не ломало выгрузку артефакта) и записывает фактический код возврата, проверенный SHA checkout
(включая merge-коммит PR) и метаданные toolchain/target в артефакт `sych-reports` (`outcomes.json`,
`sych-ci.json`, `clippy.json`) без повторного запуска Clippy. Отсутствующие доказательства остаются явно
отсутствующими; `continue-on-error` на `upload-artifact` не затирает код возврата основного гейта.

Ветка `main` требует PR, актуальную базовую ветку, зелёные `check` и `sych`; force-push и удаление ветки
запрещены. После каждого push дождитесь CI и `scripts/wait-sych` на точном текущем head и разберите все
findings, `UNKNOWN` и пробелы покрытия. Наличие сводки от `runlark-sych-reviewer[bot]` не означает
автоматического одобрения; сводка старого head или чужого бота не принимается. Менять образ, модели или
бюджеты ревьюера ради зелёного статуса запрещено. Проверки установки GitHub App и ruleset задокументированы
в [migration](migration.md).
