# Contributing to Runlark

Runlark is an Apache-2.0 open-source board for software work that agents do and people accept. Coding
agents also read [AGENTS.md](AGENTS.md); this guide states the workflow for human contributors. For
development details and gate internals, see [docs/development.md](docs/development.md) and
[docs/gates.md](docs/gates.md).

## Setup

You need Git, Bash, [mise](https://mise.jdx.dev/) and Docker (or an existing PostgreSQL URL in
`RUNLARK_TEST_POSTGRES_URL` for `scripts/with-test-postgres.mjs`). From the repository root:

```sh
scripts/setup
mise exec -- just check
```

`scripts/setup` trusts `mise.toml`, installs the pinned toolchain and linter binaries, runs `npm ci`
against `package-lock.json`, and sets `git config core.hooksPath .githooks`.

## Git hooks

Tracked hooks in `.githooks/` are enabled by `scripts/setup` and must never be bypassed (`--no-verify` is
not accepted):

- **`pre-commit`** runs `mise exec -- just lint-fast`: offline scope, file-size, formatting, Markdown,
  TOML, EditorConfig, shell, GitHub Actions (`actionlint`, `zizmor --offline`), spelling (`typos`),
  offline Markdown link/fragment checks (`lychee --offline`), skill syntax checks, `cargo fmt --check`,
  and redacted `gitleaks`.
- **`commit-msg`** runs `scripts/check-commits.mjs` and rejects commit messages that do not conform to
  Conventional Commits before a commit is created.
- **`pre-push`** clears inherited `GIT_*` variables, validates every outgoing unpublished commit message
  on every pushed ref, and runs the full `mise exec -- just check`. Run `git fetch origin` before pushing
  a new branch so remote-tracking refs identify already-published history.

## Conventional Commits

Every commit message and pull request title (used for squash merge) must follow
[Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```text
type(scope)!: description
```

- **Allowed types:** `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`,
  `revert` (reverts may also use `revert: ...`).
- `scope` and `!` are optional; `description` must be non-empty.
- Separate any commit body or `BREAKING CHANGE:` footer from the header with a blank line.
- Finish any `fixup!` or `squash!` rebase work before pushing: unfinished autosquash commits are rejected.

## File size and pull request scope

- **20 000-byte handwritten file limit:** every handwritten tracked file in the Git index must stay at or
  below **20 000 bytes** (`scripts/file-limit.mjs`). Split growing modules by responsibility; never mark
  handwritten files as generated or add debt entries to `file-limit.baseline`.
- **One issue per pull request, at most ~1500 changed lines:** keep each pull request focused on a single
  issue and small enough to review thoroughly (~1500 changed lines or fewer). Avoid speculative
  abstractions, unused options or unrelated refactors.

## Issues and domain language

- **Flick issue format:** task issues use the seven sections enforced by `.github/ISSUE_TEMPLATE/task.yml`
  (`Problem and outcome`, `Current state and evidence`, `Domain model`, `Work and boundaries`,
  `Dependencies and related work`, `Acceptance Criteria`, `Definition of Done`). **English is enough** —
  maintainers add the `<details>` Russian translation when triaging.
- **Glossary terms:** use the exact domain terms from [GLOSSARY.md](GLOSSARY.md) (`Task`, `Run`, `Stage`,
  `Step`, `Session`, `Attempt`, `Repair`, `Question`, `Decision`, `Accept`, `Agent`, `Harness`, `Team`,
  and the rest) and avoid the words listed under `_Avoid_` in each entry. Every doc statement must
  describe merged behaviour on `main` or name both the ADR and the issue that will build it.

## Architecture and gate policy

ADRs (`docs/adr/`), `easement.yml`, `easement.baseline.yml`, `file-limit.baseline`, and gate rules or
reviewer policies change **only at the owner's explicit request**. Fix architecture or lint violations in
the code per the rule's `because` message (`easement explain <path>`, `easement propose <from> <to>`),
never by loosening a gate.

## Review and merge

1. Open a pull request against `main` linking `Closes #<issue>` and listing the concrete test, command or
   output proving each acceptance criterion.
2. Both **`CI / check`** and **`Sych / sych`** (`runlark-sych-reviewer[bot]`) must complete and pass on
   the **exact current head** commit (`scripts/wait-sych <PR>`). Stale reviews from an earlier commit do
   not count.
3. Read every Sych finding, `UNKNOWN` item and coverage gap. Fix real defects on the branch and re-verify
   on the new head; explain false positives with concrete code evidence.
4. **Maintainers merge** once checks and current-head review are complete.

## Secrets and security hygiene

`runlark/runlark` is a public repository:

- **Never paste** API keys, bearer tokens, cookies, `auth.json`, OS keyring contents, private prompts,
  production data or session transcripts into issues, pull requests, commit messages, fixtures or tests.
- Report undisclosed security vulnerabilities privately as described in [SECURITY.md](SECURITY.md), never
  in a public issue or pull request.

## License

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Runlark
is licensed under the **Apache License, Version 2.0**, pursuant to **Section 5 ("Submission of
Contributions")** of [LICENSE](LICENSE), without additional terms or conditions.

<!-- markdownlint-disable MD033 -->
<details>
<summary>Русская версия</summary>
<!-- markdownlint-enable MD033 -->

Runlark — открытая (Apache-2.0) рабочая доска для разработки, где работу выполняют агенты, а результат
принимают люди. Правила для агентов-программистов собраны в [AGENTS.md](AGENTS.md); это руководство
описывает тот же порядок работы для людей. Подробности об инструментах и гейтах — в
[docs/development.md](docs/development.md) и [docs/gates.md](docs/gates.md).

## Подготовка окружения

Нужны Git, Bash, [mise](https://mise.jdx.dev/) и Docker (или адрес PostgreSQL в
`RUNLARK_TEST_POSTGRES_URL` для `scripts/with-test-postgres.mjs`). Из корня репозитория:

```sh
scripts/setup
mise exec -- just check
```

`scripts/setup` доверяет `mise.toml`, ставит закреплённые версии инструментов, выполняет `npm ci` по
`package-lock.json` и включает хуки `git config core.hooksPath .githooks`.

## Git-хуки

Отслеживаемые хуки в `.githooks/` включаются через `scripts/setup`; обходить их (`--no-verify`) нельзя:

- **`pre-commit`** запускает `mise exec -- just lint-fast`: быстрые офлайн-проверки области, размера
  файлов, форматирования, Markdown, TOML, EditorConfig, shell, GitHub Actions (`actionlint`,
  `zizmor --offline`), орфографии (`typos`), офлайн-ссылок Markdown (`lychee --offline`), синтаксиса
  скриптов навыков, `cargo fmt --check` и `gitleaks` со скрытием секретов.
- **`commit-msg`** запускает `scripts/check-commits.mjs` и отклоняет сообщения не в формате Conventional
  Commits до создания коммита.
- **`pre-push`** очищает экспортированные переменные `GIT_*`, проверяет заголовки всех новых
  неопубликованных коммитов в отправляемых ссылках и запускает полный `mise exec -- just check`. Перед
  отправкой новой ветки выполните `git fetch origin`, чтобы remote-tracking ссылки отделяли уже
  опубликованную историю.

## Формат коммитов (Conventional Commits)

Каждое сообщение коммита и заголовок pull request (используется при squash merge) должны следовать
[Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```text
type(scope)!: description
```

- **Допустимые типы:** `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`,
  `chore`, `revert` (для отката также допустимо `revert: ...`).
- `scope` и `!` необязательны; `description` не может быть пустым.
- Тело коммита и footer `BREAKING CHANGE:` отделяются от заголовка пустой строкой.
- Завершите `fixup!` и `squash!` до отправки ветки: незавершённые autosquash-коммиты отклоняются.

## Размер файлов и объём PR

- **Лимит 20 000 байт для рукописных файлов:** каждый отслеживаемый рукописный файл в индексе Git должен
  быть не больше **20 000 байт** (`scripts/file-limit.mjs`). Делите растущие модули по ответственности;
  не помечайте рукописный код как сгенерированный и не добавляйте исключения в `file-limit.baseline`.
- **Одна задача на PR, не более ~1500 изменённых строк:** один PR решает одну задачу и остаётся в пределах
  ~1500 изменённых строк без спекулятивных абстракций, неиспользуемых опций и попутных переделок.

## Задачи и язык предметной области

- **Формат задач flick:** задачи на доработку следуют семи разделам формы `.github/ISSUE_TEMPLATE/task.yml`
  (`Problem and outcome`, `Current state and evidence`, `Domain model`, `Work and boundaries`,
  `Dependencies and related work`, `Acceptance Criteria`, `Definition of Done`). **Английского
  достаточно** — перевод на русский в `<details>` при разборе добавляют мейнтейнеры.
- **Термины глоссария:** используйте точные термины из [GLOSSARY.md](GLOSSARY.md) (`Task`, `Run`, `Stage`,
  `Step`, `Session`, `Attempt`, `Repair`, `Question`, `Decision`, `Accept`, `Agent`, `Harness`, `Team` и
  другие) без слов из списков `_Avoid_`. Каждое утверждение в документации описывает уже влитый в `main`
  код либо ссылается на ADR и задачу, которая его реализует.

## Архитектура и политика гейтов

ADR (`docs/adr/`), `easement.yml`, `easement.baseline.yml`, `file-limit.baseline` и правила гейтов или
ревьюера меняются **только по прямому запросу владельца**. Нарушения архитектуры или линтеров исправляются
в коде согласно полю `because` (`easement explain <path>`, `easement propose <from> <to>`), а не
ослаблением проверки.

## Ревью и слияние

1. Откройте pull request в `main`, укажите `Closes #<issue>` и для каждого критерия приёмки приведите
   тест, команду или вывод, который его доказывает.
2. Проверки **`CI / check`** и **`Sych / sych`** (`runlark-sych-reviewer[bot]`) должны завершиться
   успешно именно на **текущем head-коммите** (`scripts/wait-sych <PR>`). Сводки со старых коммитов не
   засчитываются.
3. Разберите каждое замечание Sych, статус `UNKNOWN` и пробел покрытия: исправьте реальные дефекты и
   дождитесь ревью нового head, а ложные срабатывания обоснуйте фактами из кода.
4. **Сливают PR мейнтейнеры** после зелёных проверок и завершённого ревью текущего head.

## Секреты и гигиена публичного репозитория

Репозиторий `runlark/runlark` публичный:

- **Никогда не вставляйте** API-ключи, токены, cookies, `auth.json`, содержимое системного keyring,
  приватные промпты, рабочие данные или транскрипты сессий в задачи, PR, сообщения коммитов, фикстуры и
  тесты.
- О нераскрытых уязвимостях сообщайте только закрыто по правилам [SECURITY.md](SECURITY.md), а не в
  публичных задачах или PR.

## Лицензия

Если вы явно не указали иное, любой вклад, намеренно отправленный для включения в Runlark, лицензируется
на условиях **Apache License, Version 2.0** согласно **разделу 5 («Submission of Contributions»)** файла
[LICENSE](LICENSE), без дополнительных условий.

</details>
