set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

default:
    @just --list

setup:
    scripts/setup

fmt:
    npm run format
    taplo fmt
    shfmt -w -i 4 scripts .githooks
    cargo fmt --all
    just --fmt --unstable

# Every source language needs its real compiler, architecture and behavior gates first.
lint-scope:
    node scripts/bootstrap-scope.mjs

lint-size:
    node scripts/file-limit.mjs

lint-kernel:
    node scripts/kernel-subset.mjs

lint-arch:
    easement check --require-evidence

lint-rust:
    mkdir -p .reports
    cargo clippy --workspace --all-targets --all-features --message-format=json -- -D warnings | tee .reports/clippy.json | jq -r 'select(.reason == "compiler-message") | .message.rendered // empty'
    cargo machete
    cargo deny check

lint-ui:
    npm run lint:ui

lint-files:
    npm run format:check
    npm run lint:markdown
    taplo fmt --check
    editorconfig-checker
    shfmt -d -i 4 scripts .githooks
    shellcheck $(shfmt -f scripts .githooks)
    actionlint
    zizmor --offline --pedantic .github/workflows
    typos
    just --fmt --check --unstable
    git ls-files -z -- '*.md' ':!:.agents/skills/impeccable' ':!:.agents/skills/feod' ':!:.agents/skills/easement' | xargs -0 lychee --offline --include-fragments --no-progress

lint-skills:
    sh -n .agents/skills/impeccable/scripts/impeccable
    shellcheck --norc --shell=sh .agents/skills/impeccable/scripts/impeccable
    for source in .agents/skills/impeccable/scripts/*.js; do node --check "$source"; done
    node --check .agents/skills/feod/scripts/feod.mjs

lint-fast: lint-scope lint-size lint-kernel lint-files lint-skills
    node scripts/rust-pins.mjs
    cargo fmt --all --check
    gitleaks dir . --redact --no-banner

security:
    npm run audit

lint: lint-fast lint-arch lint-rust lint-ui security

# Observable guard behavior against isolated real Git repositories and real PostgreSQL.
test:
    node --test scripts/*.test.mjs
    node --experimental-strip-types --test packages/dsh-plugin/test/*.test.ts
    node scripts/with-test-postgres.mjs cargo test --workspace --all-targets --all-features

docs:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features

smoke:
    node scripts/with-test-postgres.mjs node scripts/smoke.mjs

# The same complete gate runs locally, in pre-push and in CI.
check: lint test docs smoke

style-fix:
    cargo fmt --all

protocol-schema:
    RUNLARK_UPDATE_SCHEMA=1 cargo test -p runlark-protocol --features schema --test schema_drift

review *args="":
    scripts/wait-sych "$@"

impeccable *args="--help":
    .agents/skills/impeccable/scripts/impeccable "$@"
