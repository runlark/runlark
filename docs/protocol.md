# Runlark JSON-RPC Protocol (v1)

`crates/runlark-protocol` defines the JSON-RPC 2.0 language ([ADR 0005](adr/0005-cli-and-json-rpc-server.md))
shared by Runlark clients and the daemon. It depends on no workspace crate so internal domain types can
evolve without silently changing wire contracts.

Today only the connection lifecycle messages (`initialize` and `initialized`), envelope types, handshake
state machine, error model, and schema generator exist. The Unix socket and `--stdio` transport, use-case
methods, server notifications, and server requests are not yet implemented. The daemon never exposes an
unauthenticated browser or non-loopback protocol listener.

## Envelope and Lifecycle

Every frame is a single UTF-8 JSON-RPC 2.0 object with `"jsonrpc": "2.0"`. Batch arrays are rejected with
`-32600`. `Message::parse` validates the envelope and keeps `params` as raw JSON (`RawValue`) until method
dispatch.

1. A connection starts in `ConnectionPhase::AwaitingInitialize`. Any request or notification before
   `initialize` fails with `-32002` (`Not initialized`).
2. The client sends `initialize` with `InitializeParams { protocolVersion, clientInfo, capabilities }`.
   If `protocolVersion` is unsupported, the server replies with `-32004` and `data: { "supported": [1] }`.
   On success it transitions to `ConnectionPhase::Ready` and returns
   `InitializeResult { protocolVersion: 1, serverInfo: { name: "runlark", version } }`.
3. A second `initialize` on a `Ready` connection fails with `-32003` (`Already initialized`).
4. After receiving `InitializeResult`, the client sends the `initialized` notification (`InitializedParams {}`).

## Naming and Wire Rules

- **Method names:** `noun/verb` (or `noun/subnoun/verb`) in `camelCase` using singular
  [glossary](../GLOSSARY.md) nouns — queries end in `read` or `list`, server notifications use a past
  participle (such as `event/appended` when added), and server requests use an imperative (such as
  `question/ask` when added). Only `initialize` and `initialized` have a single segment. Avoided glossary
  terms (`api`, `rest`, `endpoint`, `ticket`, `card`, `job`, `workspace`, `repo`, `approval`, etc.) never
  appear in method or property names, except the capability flag `experimentalApi`.
- **Fields and enums:** every struct and enum specifies `#[serde(rename_all = "camelCase")]`. Identifiers
  are single-field string newtypes (serialized as plain JSON strings). Timestamps are integer milliseconds
  since the Unix epoch (`number` in TypeScript).
- **Strict params, extensible results:** parameter structs carry `#[serde(deny_unknown_fields)]` so a
  misspelled field fails with `-32602` instead of becoming `None`. Result and notification payloads omit
  `deny_unknown_fields` so new fields can be added compatibly and clients ignore unknown fields.
- **Idempotent mutations:** mutating methods take a required client-generated `commandId` and return
  `CommandReceipt { commandId, replayed, revision? }`.
- **Channel-bound actor:** no parameter struct declares an `actor` field; who is acting is fixed by the
  client channel.
- **Secrets and logging:** `Secret` serializes as a string on the wire while `Debug` and `Display` print
  `[redacted]`. Transports log method, request ID, duration, and error code — never `params` or `result`.

## Error Model

| Code     | Meaning                      | Used when                                                                   |
| -------- | ---------------------------- | --------------------------------------------------------------------------- |
| `-32700` | Parse error                  | Frame is not valid UTF-8 JSON                                               |
| `-32600` | Invalid request              | Not a JSON-RPC 2.0 object, missing `"jsonrpc": "2.0"`, or a batch array     |
| `-32601` | Method not found             | Unknown method name                                                         |
| `-32602` | Invalid params               | Parameters fail deserialization; `data.path` names the offending field      |
| `-32603` | Internal error               | Storage or unexpected failure; `message` contains no local paths or secrets |
| `-32001` | Server overloaded            | Per-connection in-flight request limit reached; retry later                 |
| `-32002` | Not initialized              | Any message other than `initialize` before handshake completion             |
| `-32003` | Already initialized          | Duplicate `initialize` request                                              |
| `-32004` | Unsupported protocol version | `data.supported` lists `[1]`                                                |
| `-32005` | Experimental API required    | Experimental method called without `capabilities.experimentalApi: true`     |
| `-32010` | Application error            | Domain rejection; `data.kind` carries `ApplicationErrorKind`                |

`ApplicationErrorKind` is a closed `camelCase` enum: `notFound`, `revisionMismatch`,
`commandPayloadConflict`, `invalidTransition`, `humanChannelRequired`, `teamUnavailable`, and
`outcomeUnknown`.

## Versioning and Capabilities

- `protocolVersion` is the integer `1`, and the server supports `[1]`. Method names carry no version
  prefix.
- **Pre-tag rule:** until the first tagged release, `v1` may change incompatibly when the schema is
  regenerated with `just protocol-schema` and `CHANGELOG.md` documents the change. After the first tagged
  release, `v1` is additive-only and any breaking change requires `protocolVersion: 2`.
- **Capabilities (`InitializeParams.capabilities`):**
  - `experimentalApi` (default `false`): opts the connection into methods marked `experimental = true` in
    the registry; without it, calling an experimental method fails with `-32005`.
  - `optOutNotificationMethods` (default `[]`): lists server notification method names the client does not
    want delivered on this connection.

## Schema Export and Drift Check

`schemars` (JSON Schema Draft 2020-12) and `ts-rs` (in-memory `TS::export_to_string`, never `#[ts(export)]`)
sit behind the optional `schema` Cargo feature, which the daemon binary does not enable.

- Generated artifacts live in `crates/runlark-protocol/schema/json/<Type>.json` plus `json/methods.json`,
  and `crates/runlark-protocol/schema/ts/<Type>.ts` plus `ts/index.ts` and `ts/tsconfig.json`.
- Regenerate after editing protocol types:

  ```sh
  mise exec -- just protocol-schema
  ```

- `just check` runs `schema_drift` once inside `cargo test --workspace --all-targets --all-features` and
  type-checks `crates/runlark-protocol/schema/ts/index.ts` with `tsc --strict --noEmit` in `lint-ui`.
