# Разработка

```sh
scripts/setup
mise exec -- just check
```

Нужны Git, `mise`, Bash и Docker (либо заданный `RUNLARK_TEST_POSTGRES_URL` для
`scripts/with-test-postgres.mjs`); `scripts/setup` устанавливает закреплённые инструменты проекта,
зависимости npm по lockfile и отслеживаемые хуки `.githooks`. Перед добавлением нового языка исходников
подключите [соответствующие гейты](gates.md) (#92).

Обычный порядок: ветка `codex/...` от свежего `origin/main` → минимальное полное изменение → проверка
реального поведения и путей отказа → `mise exec -- just check` → PR → зелёный CI и current-head Sych.
Не сбрасывайте чужие изменения и не обходите хуки, проверки, таймауты или замечания ревью.

Перед работой прочитайте [GLOSSARY](../GLOSSARY.md), [ADR](adr/), [PRODUCT](../PRODUCT.md),
[архитектуру](architecture.md), [ROADMAP](../ROADMAP.md) и профильный `.agents/skills/*/SKILL.md`.

## Conventional Commits

Новые коммиты обязательно следуют [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):
`type(scope)!: description`. `scope` и `!` необязательны; описание непустое.
Типы проекта: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
Регистр `type` не ограничен; для единообразия используем lowercase. Тело и footer начинаются после
пустой строки. Breaking change отмечается `!` или footer `BREAKING CHANGE: ...`.

Примеры: `feat(board): add task creation`, `fix(local): reconcile interrupted run`,
`chore(git): enforce Conventional Commits`, `feat(api)!: require command revision`.
Revert оформляется как `revert: ...`; незавершённые `fixup!`/`squash!` не отправляются.
Заголовок PR тоже должен следовать формату, чтобы squash merge сохранил его.

`scripts/setup` включает `.githooks`: `pre-commit` запускает офлайн-гейт `just lint-fast`,
`commit-msg` проверяет сообщение до создания коммита; `pre-push` повторно проверяет все новые
коммиты каждого отправляемого ref, затем запускает полный `just check`. Уже опубликованная история
не переписывается. Перед отправкой новой ветки выполните
`git fetch origin`: remote-tracking refs определяют уже опубликованную историю. Если Git не может
прочитать исходный commit, проверка завершается ошибкой, а не пропускает его. Для push по URL без
configured remote проверяется вся достижимая история.

Проверка формата не определяет семантическую корректность выбранного типа и не заменяет review.
Как и другие локальные hooks, она требует установленного `core.hooksPath`; отключать её нельзя.

## Рецепты `just --list`

| Команда               | Действие                                                                                                                       |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `just` (`default`)    | печатает список рецептов `just --list`                                                                                         |
| `just setup`          | запускает `scripts/setup` (инструменты `mise`, `npm ci`, `.githooks`)                                                          |
| `just fmt`            | форматирует код и конфиги (`oxfmt`, `taplo`, `shfmt`, `cargo fmt`, `just --fmt`)                                               |
| `just lint-scope`     | проверяет допуск языков исходников (`scripts/bootstrap-scope.mjs`)                                                             |
| `just lint-size`      | проверяет лимит 20 000 байт по индексу Git (`scripts/file-limit.mjs`)                                                          |
| `just lint-arch`      | проверяет архитектурные границы `easement check --require-evidence`                                                            |
| `just lint-rust`      | запускает `cargo clippy` (JSON в `.reports/clippy.json`), `cargo machete` и `cargo deny check`                                 |
| `just lint-ui`        | проверяет строгий TypeScript, Oxlint/FEOD и Impeccable detect для `web/` (выводится в #103) и legacy DSH до #81                |
| `just lint-files`     | проверяет форматирование, Markdown, TOML, EditorConfig, shell, Actions, `zizmor`, `typos`, `just` и офлайн-ссылки `lychee`     |
| `just lint-skills`    | проверяет синтаксис локальных скриптов навыков (`impeccable`, `feod`)                                                          |
| `just lint-fast`      | быстрые офлайн-проверки `pre-commit` (`lint-scope`, `lint-size`, `lint-files`, `lint-skills`, `cargo fmt --check`, `gitleaks`) |
| `just security`       | запускает аудит npm-зависимостей (`scripts/npm-audit.mjs`)                                                                     |
| `just lint`           | объединяет `lint-fast`, `lint-arch`, `lint-rust`, `lint-ui` и `security`                                                       |
| `just test`           | запускает тесты `scripts/*.test.mjs`, тесты legacy DSH-плагина (до #81) и `cargo test --workspace` с PostgreSQL                |
| `just docs`           | собирает `cargo doc --workspace --no-deps --all-features` с `-D warnings`                                                      |
| `just smoke`          | запускает сквозной многопроцессный `scripts/smoke.mjs` с PostgreSQL                                                            |
| `just check`          | полный общий гейт (`lint`, `test`, `docs`, `smoke`) локально, в `pre-push` и в CI                                              |
| `just style-fix`      | запускает `cargo fmt --all`                                                                                                    |
| `just review [PR]`    | ждёт сводку `scripts/wait-sych` для точного текущего head PR                                                                   |
| `just impeccable ...` | запускает локальный инструмент дизайн-проверок `impeccable`                                                                    |

Перед работой с ACP, внешними `Harness`-ами и источниками квот провайдеров ([ADR 0006](adr/0006-agents-over-acp.md), #76, #80), Wasmtime/WIT или GPUI ([ADR 0007](adr/0007-native-ui-on-gpui.md), #98) сверяйте утверждения с официальной документацией конкретной версии. Не добавляйте зависимости и абстракции для ещё не используемых компонентов.

Репозиторий публичный; все CI jobs, включая ожидание Sych, работают на стандартных
GitHub-hosted `ubuntu-24.04`. Личные self-hosted runners и частная инфраструктура для CI не нужны.
Проект распространяется под лицензией [Apache License 2.0](../LICENSE); лицензии сторонних навыков сохраняются.
Не коммитьте учётные данные, личные транскрипты, рабочие данные или локальные пути окружения.
Не выполняйте production-деплой, создание платных ресурсов или публикацию образов без прямого запроса.
