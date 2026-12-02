# Runlark

[Репозиторий](https://github.com/runlark/runlark)

Runlark — открытая (Apache-2.0, self-host в первую очередь — [ADR 0004](docs/adr/0004-self-hosted-open-source-first.md))
рабочая доска для разработки, где задачи выполняют агенты, а результат принимает человек
([ADR 0003](docs/adr/0003-board-first-factory-later.md)). Основа продукта — CLI и долгоживущий демон в
Rust с локальным состоянием в SQLite и пакетами процессов на WASM: контракт протокола JSON-RPC 2.0 v1 выделен в `crates/runlark-protocol` ([docs/protocol.md](docs/protocol.md)), а демон переходит с временного REST API на транспорт JSON-RPC ([ADR 0005](docs/adr/0005-cli-and-json-rpc-server.md), #69, #72, #73) без прежнего legacy DSH (удаляется в #81),
внешние harness-ы подключаются по ACP с отдельным чтением квот аккаунта ([ADR 0006](docs/adr/0006-agents-over-acp.md), #76, #80),
а за CLI-этапом dogfooding следует нативный десктопный клиент на GPUI ([ADR 0007](docs/adr/0007-native-ui-on-gpui.md), #98).

## Состояние

Этапы B0 и срезы A0–A2 влиты в `main` (`crates/runlark-*`, `wit/`, `workflows/solo-default`,
legacy `packages/dsh-plugin` до #81 и выводимый в #103 `web/`). Сейчас **идёт перезапуск (reset in progress)**:
кодовая база переводится на тактический DDD (каркас decider-ядра и пилотный сценарий плана влиты в #51), единый транспорт и методы протокола JSON-RPC ([ADR 0005](docs/adr/0005-cli-and-json-rpc-server.md), #69, #70) и ACP ([ADR 0006](docs/adr/0006-agents-over-acp.md), #76) перед неделей реального dogfooding (#42);
сервер совместной работы A2 (`crates/runlark-server`) сохранён, но не усилен (#41). Дореформенный архив
остаётся отдельно в приватном `runlark-lagacy`.

- [Глоссарий предметной области](GLOSSARY.md)
- [Архитектурные решения (ADR 0001–0009)](docs/adr/)
- [Продукт и границы](PRODUCT.md)
- [Архитектура и ограниченные контексты](docs/architecture.md)
- [Протокол JSON-RPC 2.0 v1](docs/protocol.md)
- [План поставки и порядок перезапуска](ROADMAP.md)
- [Разработка](docs/development.md) и [гейты](docs/gates.md)
- [Безопасность](SECURITY.md) и [вклад в проект](CONTRIBUTING.md)
- [Переключение legacy и внешних интеграций](docs/migration.md)

## Разработка

```sh
scripts/setup
mise exec -- just check
```

`just check` запускает статические и архитектурные проверки (`easement`), линтеры и тесты Rust, SQLite,
PostgreSQL и WASM, проверки и тесты прежнего TS/UI-слоя (до вывода legacy DSH в #81 и `web/` в #103),
сборку `rustdoc` и сквозной многопроцессный `smoke`.

Репозиторий публичный; CI и ожидание Sych работают на стандартных GitHub-hosted `ubuntu-24.04`.
Проект распространяется под лицензией [Apache License 2.0](LICENSE).
Сторонние навыки сохраняют свои лицензии и сведения о происхождении.
