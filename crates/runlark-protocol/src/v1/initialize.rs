use serde::de::Error as DeError;
use serde::{Deserialize, Deserializer, Serialize};

/// Protocol version integer for Runlark JSON-RPC v1.
pub const PROTOCOL_VERSION_V1: u32 = 1;

/// Versions supported by this server implementation.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[u32] = &[PROTOCOL_VERSION_V1];

/// Non-empty client-generated idempotency identifier for mutating commands.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
pub struct CommandId(
    #[cfg_attr(feature = "schema", schemars(length(min = 1), regex(pattern = "\\S")))] String,
);

impl CommandId {
    /// Borrows the underlying non-empty command identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for CommandId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        if raw.trim().is_empty() {
            return Err(D::Error::custom("commandId must not be empty"));
        }
        Ok(Self(raw))
    }
}

impl TryFrom<&str> for CommandId {
    type Error = &'static str;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        if value.trim().is_empty() {
            return Err("commandId must not be empty");
        }
        Ok(Self(value.to_string()))
    }
}

impl TryFrom<String> for CommandId {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.trim().is_empty() {
            return Err("commandId must not be empty");
        }
        Ok(Self(value))
    }
}

/// Receipt returned by every mutating protocol method.
///
/// Intentionally omits `deny_unknown_fields` so v1 results can gain fields compatibly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CommandReceipt {
    pub command_id: CommandId,
    pub replayed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", ts(optional = nullable))]
    pub revision: Option<u64>,
}

/// Client metadata sent during `initialize`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientInfo {
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", ts(optional = nullable))]
    pub title: Option<String>,
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub version: String,
}

/// Per-connection capability opt-ins declared by the client during `initialize`.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientCapabilities {
    #[serde(default)]
    #[cfg_attr(feature = "schema", ts(optional, as = "Option<bool>"))]
    pub experimental_api: bool,
    #[serde(default)]
    #[cfg_attr(
        feature = "schema",
        schemars(extend("uniqueItems" = true)),
        ts(optional, as = "Option<Vec<String>>")
    )]
    pub opt_out_notification_methods: Vec<String>,
}

/// Parameters for the `initialize` lifecycle request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InitializeParams {
    pub protocol_version: u32,
    pub client_info: ClientInfo,
    #[serde(default)]
    #[cfg_attr(feature = "schema", ts(optional, as = "Option<ClientCapabilities>"))]
    pub capabilities: ClientCapabilities,
}

/// Server identity returned by `initialize`.
///
/// Intentionally omits `deny_unknown_fields` so v1 server metadata can gain fields compatibly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub name: String,
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub version: String,
}

impl ServerInfo {
    /// Constructs a `ServerInfo` identifying the `"runlark"` daemon.
    #[must_use]
    pub fn runlark(version: impl Into<String>) -> Self {
        Self {
            name: "runlark".to_string(),
            version: version.into(),
        }
    }
}

/// Result of a successful `initialize` handshake request.
///
/// Intentionally omits `deny_unknown_fields` so v1 results can gain fields compatibly while
/// clients ignore unknown fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    pub protocol_version: u32,
    pub server_info: ServerInfo,
}

/// Parameters for the `initialized` client lifecycle notification.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InitializedParams {}
