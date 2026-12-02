---
name: runlark-workflows
description: Use for Runlark domain, read models, local durable runs, SQLite, optional collaboration, harness adapters, runner ownership, authorization, budgets or decisions.
---

# Durable workflow boundaries

Read [GLOSSARY](../../../GLOSSARY.md), [architecture](../../../docs/architecture.md) and
[ADRs 0001–0009](../../../docs/adr/). Distinguish merged behaviour on `main` from decided reset targets
(cite ADR + issue) and from legacy DSH code scheduled for removal in #81. Legacy ADRs, Temporal and the
PostgreSQL solo engine remain in the separate `runlark-lagacy` repository.

## Facts and views

Trace a new screen field: field → view → recorded fact → the command or operation that caused it.
A view folds recorded facts; where it would have to infer what happened, record the fact and
update the model in the same change. Snapshot state and its event cursor must agree.

## Ownership

Rust daemon owns `Task`, `Run`, `Stage`, `Step`, `Attempt`, `Command`, `Decision`, `Queue`, `Slot`,
`Budget`, `Worktree` admission and `Reconciliation`. SQLite owns local durable state, event journal and
outbox. External `Harness` programs driven over ACP ([ADR 0006](../../../docs/adr/0006-agents-over-acp.md), #76; today's `packages/dsh-plugin` bridge is legacy DSH until #81) own conversations (`Session`), model
turns and harness-side tools; an `Agent` never records a `Decision` or completes a `Task`
([ADR 0001](../../../docs/adr/0001-honest-agent-threat-model.md), #53, #55, #79). Long waits (`Waiting for
answer`, `Waiting for acceptance`) hold no `Slot` and survive daemon or harness restarts without an
in-memory promise or live WASM instance. In `Team` mode `runlark-server` orders shared commands and assigns
one `Runner` with a `Lease epoch` (hardening in #41); an offline client never commits shared authority
locally. Sych owns repository CI reviews and its internal ledger. UI clients never schedule independently.

## Before an external effect

1. Authenticate and validate project/team scope and current permission; do not trust historic authorization.
2. Persist the `Intent` with a stable `Command` ID and outbox entry in one durable transaction; commit the
   transaction before network or subprocess I/O (#64, #65).
3. Preserve operation identity across delivery retries and restart. A lost response is `Unknown`, not a
   fresh semantic attempt. Resolve it through `Reconciliation` (#84).
4. Enforce `Lease epoch` fencing at the actual writer, with one writable `Worktree` owner. Deduplicate
   verified incoming events in an inbox.

Pure transitions and deciders ([ADR 0002](../../../docs/adr/0002-tactical-ddd-strangler.md), [ADR 0009](../../../docs/adr/0009-deciders-are-proved-in-lean.md), #51, #133) have no SQL, HTTP, Git,
wall-clock, environment, filesystem or model effects. Persist effects before dispatch. Same `Command` ID
and immutable body replays the original result (#64); a changed body with the same ID is a conflict. Prompt
submission, stop requests, resume and `Worktree` lifecycle of managed sessions pass through the Rust
command boundary ([ADR 0005](../../../docs/adr/0005-cli-and-json-rpc-server.md), #68, #70; legacy DSH interceptor until #81). Replaying local events does not make external effects idempotent.

## Acceptance and recovery

- Keep execution, checks, `Evidence manifest` completeness ([ADR 0002](../../../docs/adr/0002-tactical-ddd-strangler.md), #56) and human `Accept` (#53) separate.
- Bind every `Decision` (`Decision binding`) to exact plan version, head/base commits, policy and
  `Evidence manifest` digest ([ADR 0002](../../../docs/adr/0002-tactical-ddd-strangler.md), #54, #56).
  Re-check head and authorization immediately before publishing.
- `Cancel requested` is not `Stopped`. Confirm stop/exit, clean resources, then release the `Slot` (#62).
  `Unknown` outcomes remain visible.
- Enforce run `Budget` (turns, repairs, time and tokens) separately from account `Quota` windows read
  outside ACP ([ADR 0006](../../../docs/adr/0006-agents-over-acp.md), #61, #66, #80); unknown cost or
  quota stays `Unknown`.
- Pin plan version, Git base, policy and `Workflow` package `manifest.json` / validator digest in the
  `Run`. Keep packages needed by unfinished runs. Validate migration integrity and back up before migrating
  (#67); test restart, lost ACK, duplicate events, revoked permissions, unreachable-runner cancellation,
  stale revisions and version overlap.
- Separate `Worktree` checkouts for concurrent writers. One `Run` has one owner; never automatically
  transfer an active `Run` to another machine on lost connectivity. Shared start/accept/publish wait for
  `runlark-server`.
- Same-user developer credentials are not sandbox isolation ([ADR 0001](../../../docs/adr/0001-honest-agent-threat-model.md);
  `Sandbox` confinement is #44 / #131). WASM capability limits constrain only guest validators, not host
  code. Test the actual execution profile's side-effect boundaries.

Do not create a new workflow type, abstraction, microservice or crate for each customer scenario. Compose existing verified steps when they exist. No feature is complete with a mocked runner, in-memory financial ledger or no-op Sych adapter.
