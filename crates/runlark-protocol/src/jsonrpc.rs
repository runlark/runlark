use crate::error::{ApplicationErrorKind, ErrorCode};
use crate::v1::SUPPORTED_PROTOCOL_VERSIONS;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Value, json};

/// Required JSON-RPC wire version string.
pub const JSONRPC_VERSION: &str = "2.0";

/// Exact wire version tag (`"2.0"`) carried by every JSON-RPC 2.0 envelope.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(ts_rs::TS))]
pub enum JsonRpcVersion {
    #[default]
    #[serde(rename = "2.0")]
    V2,
}

#[cfg(feature = "schema")]
impl schemars::JsonSchema for JsonRpcVersion {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("JsonRpcVersion")
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "const": "2.0"
        })
    }
}

/// JSON-RPC 2.0 request correlation identifier (integer or string).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(untagged)]
pub enum RequestId {
    Integer(i64),
    String(String),
}

/// JSON-RPC 2.0 error payload inside an [`ErrorResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ErrorObject {
    pub code: i32,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", ts(optional, type = "unknown"))]
    pub data: Option<Value>,
}

impl ErrorObject {
    /// Constructs an error object with no `data` payload.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code: code.code(),
            message: message.into(),
            data: None,
        }
    }

    /// Constructs an error object using [`ErrorCode::default_message`].
    #[must_use]
    pub fn from_code(code: ErrorCode) -> Self {
        Self::new(code, code.default_message())
    }

    /// Constructs a `-32700 Parse error` object.
    #[must_use]
    pub fn parse_error(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ParseError, message)
    }

    /// Constructs a `-32600 Invalid request` object.
    #[must_use]
    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidRequest, message)
    }

    /// Constructs a `-32601 Method not found` object.
    #[must_use]
    pub fn method_not_found(method: &str) -> Self {
        Self::new(
            ErrorCode::MethodNotFound,
            format!("Method not found: {method}"),
        )
    }

    /// Constructs a `-32602 Invalid params` object with an optional field path.
    #[must_use]
    pub fn invalid_params(message: impl Into<String>, path: Option<String>) -> Self {
        let data = path.map(|p| json!({ "path": p }));
        Self {
            code: ErrorCode::InvalidParams.code(),
            message: message.into(),
            data,
        }
    }

    /// Constructs a `-32602 Invalid params` object from a `serde_path_to_error` failure,
    /// populating `data.path` for unknown, missing, and mistyped fields.
    #[must_use]
    pub fn invalid_params_from_serde(err: &serde_path_to_error::Error<serde_json::Error>) -> Self {
        let inner_msg = err.inner().to_string();
        let tracked = err.path().to_string();
        let field_path = extract_serde_field_path(&tracked, &inner_msg);
        Self::invalid_params("Invalid params", field_path)
    }

    /// Constructs a `-32004 Unsupported protocol version` object listing supported versions.
    #[must_use]
    pub fn unsupported_protocol_version() -> Self {
        Self {
            code: ErrorCode::UnsupportedProtocolVersion.code(),
            message: ErrorCode::UnsupportedProtocolVersion
                .default_message()
                .to_string(),
            data: Some(json!({ "supported": SUPPORTED_PROTOCOL_VERSIONS })),
        }
    }

    /// Constructs a `-32010 Application error` object with a typed [`ApplicationErrorKind`].
    #[must_use]
    pub fn application_error(kind: ApplicationErrorKind, message: impl Into<String>) -> Self {
        Self {
            code: ErrorCode::ApplicationError.code(),
            message: message.into(),
            data: Some(json!({ "kind": kind.as_str() })),
        }
    }
}

fn extract_backticked_name<'a>(msg: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = msg.strip_prefix(prefix)?;
    let end = rest.find('`')?;
    Some(&rest[..end])
}

fn extract_serde_field_path(tracked_path: &str, inner_msg: &str) -> Option<String> {
    let missing = extract_backticked_name(inner_msg, "missing field `");

    match (tracked_path, missing) {
        ("." | "", Some(field)) => Some(field.to_string()),
        (base, Some(field)) => Some(format!("{base}.{field}")),
        ("." | "", None) => {
            extract_backticked_name(inner_msg, "unknown field `").map(str::to_string)
        }
        (base, None) => Some(base.to_string()),
    }
}

/// JSON-RPC 2.0 request message carrying raw unparsed `params`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub jsonrpc: JsonRpcVersion,
    pub id: RequestId,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", ts(optional, type = "unknown"))]
    pub params: Option<Box<RawValue>>,
}

impl Request {
    /// Creates a new JSON-RPC 2.0 request envelope.
    #[must_use]
    pub fn new(id: RequestId, method: impl Into<String>, params: Option<Box<RawValue>>) -> Self {
        Self {
            jsonrpc: JsonRpcVersion::V2,
            id,
            method: method.into(),
            params,
        }
    }
}

/// JSON-RPC 2.0 notification message (`id` forbidden) carrying raw unparsed `params`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Notification {
    pub jsonrpc: JsonRpcVersion,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", ts(optional, type = "unknown"))]
    pub params: Option<Box<RawValue>>,
}

impl Notification {
    /// Creates a new JSON-RPC 2.0 notification envelope.
    #[must_use]
    pub fn new(method: impl Into<String>, params: Option<Box<RawValue>>) -> Self {
        Self {
            jsonrpc: JsonRpcVersion::V2,
            method: method.into(),
            params,
        }
    }
}

/// Successful JSON-RPC 2.0 response envelope carrying `result` without `error`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SuccessResponse {
    pub jsonrpc: JsonRpcVersion,
    pub id: RequestId,
    #[cfg_attr(feature = "schema", ts(type = "unknown"))]
    pub result: Box<RawValue>,
}

/// Error JSON-RPC 2.0 response envelope carrying `error` without `result`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ErrorResponse {
    pub jsonrpc: JsonRpcVersion,
    #[cfg_attr(
        feature = "schema",
        schemars(required, schema_with = "nullable_request_id_schema")
    )]
    pub id: Option<RequestId>,
    pub error: ErrorObject,
}

#[cfg(feature = "schema")]
fn nullable_request_id_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
    let req_id_ref = generator.subschema_for::<RequestId>();
    schemars::json_schema!({
        "anyOf": [
            req_id_ref,
            { "type": "null" }
        ]
    })
}

/// JSON-RPC 2.0 response message (`SuccessResponse` or `ErrorResponse`, mutually exclusive).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(untagged)]
pub enum Response {
    Success(SuccessResponse),
    Error(ErrorResponse),
}

impl Response {
    /// Creates a successful JSON-RPC 2.0 response envelope.
    #[must_use]
    pub fn success(id: RequestId, result: Box<RawValue>) -> Self {
        Self::Success(SuccessResponse {
            jsonrpc: JsonRpcVersion::V2,
            id,
            result,
        })
    }

    /// Creates an error JSON-RPC 2.0 response envelope.
    #[must_use]
    pub fn error(id: Option<RequestId>, error: ErrorObject) -> Self {
        Self::Error(ErrorResponse {
            jsonrpc: JsonRpcVersion::V2,
            id,
            error,
        })
    }
}

/// Parsed JSON-RPC 2.0 envelope prior to method-specific parameter decoding.
#[derive(Debug, Clone)]
pub enum Message {
    Request(Request),
    Notification(Notification),
    Response(Response),
}

#[derive(Default)]
enum FieldSlot<T> {
    #[default]
    Absent,
    Present(T),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for FieldSlot<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self::Present)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEnvelope {
    #[serde(default)]
    jsonrpc: FieldSlot<Box<RawValue>>,
    #[serde(default)]
    id: FieldSlot<Box<RawValue>>,
    #[serde(default)]
    method: FieldSlot<Box<RawValue>>,
    #[serde(default)]
    params: FieldSlot<Box<RawValue>>,
    #[serde(default)]
    result: FieldSlot<Box<RawValue>>,
    #[serde(default)]
    error: FieldSlot<Box<RawValue>>,
}

impl Message {
    /// Parses a single JSON-RPC 2.0 frame from UTF-8 bytes while keeping `params` as [`RawValue`].
    ///
    /// # Errors
    /// Returns `-32700` on invalid UTF-8/JSON and `-32600` on missing/wrong `"jsonrpc"`, batch
    /// arrays, or malformed envelopes.
    pub fn parse(bytes: &[u8]) -> Result<Self, ErrorObject> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| ErrorObject::parse_error("Frame is not valid UTF-8"))?;
        let raw_frame = serde_json::from_str::<&RawValue>(text)
            .map_err(|_| ErrorObject::parse_error("Invalid JSON"))?;

        let trimmed = raw_frame.get().trim_start();
        if trimmed.starts_with('[') {
            return Err(ErrorObject::invalid_request(
                "JSON-RPC batch arrays are not supported",
            ));
        }
        if !trimmed.starts_with('{') {
            return Err(ErrorObject::invalid_request(
                "JSON-RPC message must be a JSON object",
            ));
        }

        let env = serde_json::from_str::<RawEnvelope>(raw_frame.get())
            .map_err(|_| ErrorObject::invalid_request("Malformed JSON-RPC envelope"))?;

        let FieldSlot::Present(raw_version) = env.jsonrpc else {
            return Err(ErrorObject::invalid_request("Missing \"jsonrpc\" version"));
        };
        serde_json::from_str::<JsonRpcVersion>(raw_version.get())
            .map_err(|_| ErrorObject::invalid_request("\"jsonrpc\" must be \"2.0\""))?;

        match env.method {
            FieldSlot::Present(raw_method) => {
                Self::parse_call(&raw_method, env.id, env.params, &env.result, &env.error)
            }
            FieldSlot::Absent => Self::parse_response(env.id, &env.params, env.result, env.error),
        }
    }

    fn parse_call(
        raw_method: &RawValue,
        id_slot: FieldSlot<Box<RawValue>>,
        params_slot: FieldSlot<Box<RawValue>>,
        result_slot: &FieldSlot<Box<RawValue>>,
        error_slot: &FieldSlot<Box<RawValue>>,
    ) -> Result<Self, ErrorObject> {
        if matches!(result_slot, FieldSlot::Present(_))
            || matches!(error_slot, FieldSlot::Present(_))
        {
            return Err(ErrorObject::invalid_request(
                "Request or notification must not contain \"result\" or \"error\"",
            ));
        }

        let method = serde_json::from_str::<String>(raw_method.get())
            .map_err(|_| ErrorObject::invalid_request("\"method\" must be a string"))?;
        if method.is_empty() {
            return Err(ErrorObject::invalid_request("\"method\" must not be empty"));
        }

        let params = match params_slot {
            FieldSlot::Absent => None,
            FieldSlot::Present(raw) => Some(raw),
        };

        match id_slot {
            FieldSlot::Absent => Ok(Self::Notification(Notification::new(method, params))),
            FieldSlot::Present(raw_id) => {
                let id = serde_json::from_str::<RequestId>(raw_id.get()).map_err(|_| {
                    ErrorObject::invalid_request("Request \"id\" must be an integer or string")
                })?;
                Ok(Self::Request(Request::new(id, method, params)))
            }
        }
    }

    fn parse_response(
        id_slot: FieldSlot<Box<RawValue>>,
        params_slot: &FieldSlot<Box<RawValue>>,
        result_slot: FieldSlot<Box<RawValue>>,
        error_slot: FieldSlot<Box<RawValue>>,
    ) -> Result<Self, ErrorObject> {
        if matches!(params_slot, FieldSlot::Present(_)) {
            return Err(ErrorObject::invalid_request(
                "Response must not contain \"params\"",
            ));
        }

        let FieldSlot::Present(raw_id) = id_slot else {
            return Err(ErrorObject::invalid_request("Response must contain \"id\""));
        };

        match (result_slot, error_slot) {
            (FieldSlot::Present(result), FieldSlot::Absent) => {
                let id = serde_json::from_str::<RequestId>(raw_id.get()).map_err(|_| {
                    ErrorObject::invalid_request(
                        "Success response \"id\" must be an integer or string",
                    )
                })?;
                Ok(Self::Response(Response::success(id, result)))
            }
            (FieldSlot::Absent, FieldSlot::Present(raw_err)) => {
                let id = serde_json::from_str::<Option<RequestId>>(raw_id.get()).map_err(|_| {
                    ErrorObject::invalid_request(
                        "Error response \"id\" must be integer, string, or null",
                    )
                })?;
                let error = serde_json::from_str::<ErrorObject>(raw_err.get()).map_err(|_| {
                    ErrorObject::invalid_request("Invalid JSON-RPC \"error\" object")
                })?;
                Ok(Self::Response(Response::error(id, error)))
            }
            _ => Err(ErrorObject::invalid_request(
                "Response must contain exactly one of \"result\" or \"error\"",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::ClientRequest;

    #[test]
    fn parse_rejects_missing_jsonrpc_with_invalid_request() {
        let err = Message::parse(br#"{"id":1,"method":"initialize","params":{}}"#)
            .expect_err("missing jsonrpc must fail");
        assert_eq!(err.code, ErrorCode::InvalidRequest.code());
    }

    #[test]
    fn parse_rejects_batch_array_with_invalid_request() {
        let err = Message::parse(br#"[{"jsonrpc":"2.0","id":1,"method":"initialize"}]"#)
            .expect_err("batch array must fail");
        assert_eq!(err.code, ErrorCode::InvalidRequest.code());
    }

    #[test]
    fn parse_rejects_invalid_json_with_parse_error() {
        let err =
            Message::parse(br#"{"jsonrpc":"2.0","id":1"#).expect_err("truncated json must fail");
        assert_eq!(err.code, ErrorCode::ParseError.code());
    }

    #[test]
    fn unknown_initialize_params_field_returns_invalid_params_with_data_path() {
        let frame = br#"{
            "jsonrpc": "2.0",
            "id": "req-1",
            "method": "initialize",
            "params": {
                "protocolVersion": 1,
                "clientInfo": { "name": "cli", "version": "0.1.0" },
                "unexpectedOption": true
            }
        }"#;
        let msg = Message::parse(frame).expect("valid envelope");
        let Message::Request(req) = msg else {
            panic!("expected request");
        };
        let err = ClientRequest::parse(&req.method, req.params.as_deref())
            .expect_err("unknown params field must fail");
        assert_eq!(err.code, ErrorCode::InvalidParams.code());
        assert_eq!(
            err.data
                .as_ref()
                .and_then(|d| d.get("path"))
                .and_then(Value::as_str),
            Some("unexpectedOption")
        );
    }

    #[test]
    fn nested_unknown_params_field_reports_dotted_data_path() {
        let frame = br#"{
            "jsonrpc": "2.0",
            "id": 2,
            "method": "initialize",
            "params": {
                "protocolVersion": 1,
                "clientInfo": { "name": "cli", "version": "0.1.0", "extraClientKey": 1 }
            }
        }"#;
        let Message::Request(req) = Message::parse(frame).expect("valid envelope") else {
            panic!("expected request");
        };
        let err = ClientRequest::parse(&req.method, req.params.as_deref())
            .expect_err("nested unknown field must fail");
        assert_eq!(err.code, ErrorCode::InvalidParams.code());
        assert_eq!(
            err.data
                .as_ref()
                .and_then(|d| d.get("path"))
                .and_then(Value::as_str),
            Some("clientInfo.extraClientKey")
        );
    }
}
