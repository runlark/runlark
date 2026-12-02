use serde::{Deserialize, Serialize};

/// Standard and Runlark-reserved JSON-RPC 2.0 error codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    /// `-32700` — frame is not valid UTF-8 JSON.
    ParseError,
    /// `-32600` — not a JSON-RPC 2.0 object, missing `"jsonrpc": "2.0"`, or a batch array.
    InvalidRequest,
    /// `-32601` — unknown method name.
    MethodNotFound,
    /// `-32602` — method parameters failed validation; `data.path` names the offending field.
    InvalidParams,
    /// `-32603` — storage or unexpected internal failure (no local paths or secrets in message).
    InternalError,
    /// `-32001` — per-connection in-flight request cap reached; retry later.
    ServerOverloaded,
    /// `-32002` — request or notification arrived before `initialize`.
    NotInitialized,
    /// `-32003` — a second `initialize` arrived after handshake completion.
    AlreadyInitialized,
    /// `-32004` — requested `protocolVersion` is unsupported; `data.supported` lists `[1]`.
    UnsupportedProtocolVersion,
    /// `-32005` — experimental method invoked without `capabilities.experimentalApi = true`.
    ExperimentalApiRequired,
    /// `-32010` — domain/application rejection; `data.kind` carries [`ApplicationErrorKind`].
    ApplicationError,
}

impl ErrorCode {
    /// Returns the numeric wire code for this JSON-RPC error.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::ParseError => -32700,
            Self::InvalidRequest => -32600,
            Self::MethodNotFound => -32601,
            Self::InvalidParams => -32602,
            Self::InternalError => -32603,
            Self::ServerOverloaded => -32001,
            Self::NotInitialized => -32002,
            Self::AlreadyInitialized => -32003,
            Self::UnsupportedProtocolVersion => -32004,
            Self::ExperimentalApiRequired => -32005,
            Self::ApplicationError => -32010,
        }
    }

    /// Maps a wire integer back to a known [`ErrorCode`], if defined.
    #[must_use]
    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            -32700 => Some(Self::ParseError),
            -32600 => Some(Self::InvalidRequest),
            -32601 => Some(Self::MethodNotFound),
            -32602 => Some(Self::InvalidParams),
            -32603 => Some(Self::InternalError),
            -32001 => Some(Self::ServerOverloaded),
            -32002 => Some(Self::NotInitialized),
            -32003 => Some(Self::AlreadyInitialized),
            -32004 => Some(Self::UnsupportedProtocolVersion),
            -32005 => Some(Self::ExperimentalApiRequired),
            -32010 => Some(Self::ApplicationError),
            _ => None,
        }
    }

    /// Returns the canonical human-readable summary for this error code.
    #[must_use]
    pub const fn default_message(self) -> &'static str {
        match self {
            Self::ParseError => "Parse error",
            Self::InvalidRequest => "Invalid request",
            Self::MethodNotFound => "Method not found",
            Self::InvalidParams => "Invalid params",
            Self::InternalError => "Internal error",
            Self::ServerOverloaded => "Server overloaded",
            Self::NotInitialized => "Not initialized",
            Self::AlreadyInitialized => "Already initialized",
            Self::UnsupportedProtocolVersion => "Unsupported protocol version",
            Self::ExperimentalApiRequired => "Experimental API required",
            Self::ApplicationError => "Application error",
        }
    }
}

/// Closed discriminator carried in `error.data.kind` for `-32010` application errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ApplicationErrorKind {
    NotFound,
    RevisionMismatch,
    CommandPayloadConflict,
    InvalidTransition,
    HumanChannelRequired,
    TeamUnavailable,
    OutcomeUnknown,
}

impl ApplicationErrorKind {
    /// Returns the wire `camelCase` identifier for this application error kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "notFound",
            Self::RevisionMismatch => "revisionMismatch",
            Self::CommandPayloadConflict => "commandPayloadConflict",
            Self::InvalidTransition => "invalidTransition",
            Self::HumanChannelRequired => "humanChannelRequired",
            Self::TeamUnavailable => "teamUnavailable",
            Self::OutcomeUnknown => "outcomeUnknown",
        }
    }
}

/// Structured `error.data` payload for `-32010` application rejections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ApplicationErrorData {
    pub kind: ApplicationErrorKind,
}

/// Structured `error.data` payload for `-32602` invalid parameter errors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct InvalidParamsData {
    pub path: String,
}

/// Structured `error.data` payload for `-32004` unsupported protocol version errors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct UnsupportedProtocolVersionData {
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub supported: Vec<u32>,
}
