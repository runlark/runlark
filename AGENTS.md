# Runlark agent rules

<!-- AUTONOMY DIRECTIVE — DO NOT REMOVE -->

Execute authorized work to completion. Do not ask for permission on ordinary reversible local
edit/test/verify steps. Preserve others' changes. Use native subagents for independent bounded
work when it materially improves throughput. Escalate only genuine ambiguity, missing authority,
production changes or destructive operations.
<!-- END AUTONOMY DIRECTIVE -->

## Read first

Read [README](README.md), [GLOSSARY](GLOSSARY.md), [ADRs 0001–0009](docs/adr/), [PRODUCT](PRODUCT.md),
[architecture](docs/architecture.md), [development](docs/development.md), [gates](docs/gates.md) and
[ROADMAP](ROADMAP.md). The ADRs in `docs/adr/` and the reset epics define the target direction; A0–A2 code
exists on `main` and is being migrated incrementally ([ADR 0002](docs/adr/0002-tactical-ddd-strangler.md), #51).
Separate implemented behaviour from decided-not-built work (cite ADR + issue) and from legacy code
scheduled for removal (legacy DSH in #81; `web/` in #103). Legacy history and old ADRs live in
`runlark-lagacy`; do not rewrite or import their obsolete runtime assumptions.

## Skills

Read the matching `.agents/skills/*/SKILL.md` before changing its area:

- `runlark-development`: every implementation, fix, refactor or dependency decision.
- `runlark-review`: CI, GitHub, reviews and delivery. Sych is mandatory for this repo's changes.
- `runlark-rust`: Rust code/contracts/dependencies, pinned stable toolchain and Google Rust style.
- `runlark-workflows`: domain, storage, adapters, ownership, authorization, budgets and decisions.
  Interpret references to old Temporal/PostgreSQL solo runtime as legacy-specific; local storage is SQLite.
- `easement`: new files/imports and architecture verification. Run `easement explain`/`propose` before
  adding files or cross-component imports; keep strict `--require-evidence` in `just check`.
- `impeccable`: UI/UX design or review, including the native GPUI design contract ([ADR 0007](docs/adr/0007-native-ui-on-gpui.md), #98, #99) and any `web/` maintenance before #103.
- `modern-web-guidance`, `feod`, `reatom`, `reatom-async`, `reatom-review`, `reatom-api-design`:
  scoped strictly to legacy `web/` maintenance until `web/` is retired in #103 (keep React/Mantine
  adapters and props-only presentation there; never adopt `@reatom/jsx`).

`web/` shipped in A1/A2 on top of legacy DSH (#81) and is retired in #103; the visual contract is being
rewritten for the native GPUI client ([ADR 0007](docs/adr/0007-native-ui-on-gpui.md), #99).
No architecture policy is loosened to make a check pass. New declarations must describe the selected
product and land with evidence, not grant speculative future imports.

## Change flow

1. Work on your branch `codex/...` from fresh `origin/main`; never reset/clean others' work.
2. Read affected contracts/callers. Make the smallest complete change. Prefer existing utilities and
   deletion to new layers. No unused speculative dependencies, adapters, options or fallbacks.
3. Reproduce bugs before fixing. For cleanup write a plan and lock missing behavior with meaningful
   regression tests first; separate writer/reviewer passes. Tests prove observable behavior.
4. Product source must add actual compiler, architecture, behavior and smoke checks in the same PR;
   `scripts/bootstrap-scope.mjs` fails closed until that integration. Do not simply delete the guard.
5. Run `mise exec -- just check` and exercise the real changed path and failures before pushing.
   Conventional Commits are mandatory: `type(scope)!: description` (scope and `!` optional).
   Types: feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert.
   Separate any body/footer from the header with a blank line. Use `revert: ...` for reverts;
   finish fixup/squash work before pushing. Keep PR titles conventional for squash merge.
   Hooks: pre-commit `just lint-fast`, commit-msg validates the message, pre-push validates every
   outgoing unpublished commit before `just check`. Fetch the configured remote before a new
   branch push; already-published history is preserved. Never bypass a failing hook.
6. Open a PR. After every push wait for green `check` and `scripts/wait-sych` for the current head.
   Read all findings, UNKNOWN and coverage gaps; fix defects and explain accepted risks/false positives.
   A summary's availability is not approval. Never merge with missing review or failing checks.
7. Update affected contracts/docs and changelog. Report observed verification, limitations and risks.

Initial empty-repository seed is the sole unavoidable main bootstrap; all substantive changes use PRs.

## Invariants

- Domain is pure. Parse external input and verify scope/rights at boundaries. No external effect
  inside a database transaction or deterministic transition.
- Persist intent before dispatch. Stable command IDs, immutable body, expected revision and durable
  inbox/outbox where needed. Same ID with different payload is a conflict, never a new effect.
- Unknown delivery/outcome/cost remains unknown until reconciled. Cancel requested is not stopped.
- Decisions bind plan/head/base/policy/evidence versions. Acceptance is a human decision.
- One owner per active run; separate worktrees for concurrent writers. Writer-side fencing and
  current authorization at effect boundaries; native developer access is not container isolation.
- Unsafe is forbidden. Rust lints are inherited by all crates, Clippy warnings fail CI, stable 2024
  edition/rustfmt, no broad warning suppressions. Commit lockfiles and check advisories/licenses.
- Every handwritten tracked file stays within 20 000 bytes under the inherited indexed size gate.
  No legacy debt baseline. Generated/vendored exemptions require genuine provenance.
- ADRs, easement policy/baseline and gate debt exceptions change only at the owner's direct request.
  This reset authorizes the new architecture's initial declarations, not later policy bypasses.
- ACP, harnesses, provider quota APIs ([ADR 0006](docs/adr/0006-agents-over-acp.md), #76, #80), Wasmtime
  and external API claims require official, version-bound evidence before use.
- Sych remains standalone. Do not open its DB, embed its engine, or change reviewer image/models/
  budgets/policy to make a review green. App keys and provider credentials stay outside Actions.
- The new `runlark/runlark` repository is public; legacy remains private. All Actions jobs use
  standard GitHub-hosted `ubuntu-24.04` runners, including the Sych waiter. Do not require the
  owner's self-hosted runners or private infrastructure for CI. Keep read-only permissions,
  SHA-pinned actions, current-head checks and the shared local/CI gate.
  No credentials, personal transcripts or production data in Git.
  No production deployment, paid resource creation or image publication without a request.
- Bootstrap migration preserves old refs, worktrees, ignored data and settings; follow
  [migration](docs/migration.md) and verify both external repository identities.
