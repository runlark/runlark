use crate::error::ErrorCode;
use crate::jsonrpc::ErrorObject;
use crate::registry::MethodDescriptor;
use crate::v1::{
    InitializeParams, InitializeResult, PROTOCOL_VERSION_V1, SUPPORTED_PROTOCOL_VERSIONS,
    ServerInfo,
};

/// Per-connection handshake lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectionPhase {
    AwaitingInitialize,
    Ready,
}

/// Lightweight target descriptor accepted by [`admit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodRef<'a> {
    pub name: &'a str,
    pub experimental: bool,
}

impl<'a> From<&'a str> for MethodRef<'a> {
    fn from(name: &'a str) -> Self {
        let experimental =
            crate::registry::lookup_method(name).is_some_and(|desc| desc.experimental);
        Self { name, experimental }
    }
}

impl<'a> From<&'a MethodDescriptor> for MethodRef<'a> {
    fn from(desc: &'a MethodDescriptor) -> Self {
        Self {
            name: desc.method,
            experimental: desc.experimental,
        }
    }
}

impl MethodRef<'static> {
    /// Constructs a method target marked as experimental.
    #[must_use]
    pub const fn experimental(name: &'static str) -> Self {
        Self {
            name,
            experimental: true,
        }
    }
}

/// Pure connection admission gate enforcing `initialize` ordering and experimental opt-in.
///
/// # Errors
/// Returns `-32002` before `initialize`, `-32003` on a duplicate `initialize`, and `-32005` when
/// an experimental method is called without `experimental_enabled`.
pub fn admit<'a>(
    phase: ConnectionPhase,
    method: impl Into<MethodRef<'a>>,
    experimental_enabled: bool,
) -> Result<(), ErrorCode> {
    let target = method.into();
    match phase {
        ConnectionPhase::AwaitingInitialize => {
            if target.name == "initialize" {
                Ok(())
            } else {
                Err(ErrorCode::NotInitialized)
            }
        }
        ConnectionPhase::Ready => {
            if target.name == "initialize" {
                Err(ErrorCode::AlreadyInitialized)
            } else if target.experimental && !experimental_enabled {
                Err(ErrorCode::ExperimentalApiRequired)
            } else {
                Ok(())
            }
        }
    }
}

/// Validates and completes the `initialize` handshake transition.
///
/// # Errors
/// Returns `-32003` if already initialized or `-32004` (with `data.supported == [1]`) if
/// `params.protocol_version` is unsupported.
pub fn complete_initialize(
    phase: ConnectionPhase,
    params: &InitializeParams,
    server_version: &str,
) -> Result<(ConnectionPhase, InitializeResult), ErrorObject> {
    admit(phase, "initialize", params.capabilities.experimental_api)
        .map_err(ErrorObject::from_code)?;

    if !SUPPORTED_PROTOCOL_VERSIONS.contains(&params.protocol_version) {
        return Err(ErrorObject::unsupported_protocol_version());
    }

    Ok((
        ConnectionPhase::Ready,
        InitializeResult {
            protocol_version: PROTOCOL_VERSION_V1,
            server_info: ServerInfo::runlark(server_version),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1::{ClientCapabilities, ClientInfo};
    use serde_json::json;

    fn sample_init_params(protocol_version: u32, experimental_api: bool) -> InitializeParams {
        InitializeParams {
            protocol_version,
            client_info: ClientInfo {
                name: "runlark-cli".to_string(),
                title: None,
                version: "0.1.0".to_string(),
            },
            capabilities: ClientCapabilities {
                experimental_api,
                opt_out_notification_methods: Vec::new(),
            },
        }
    }

    #[test]
    fn admit_rejects_any_method_before_initialize_with_not_initialized() {
        assert_eq!(
            admit(ConnectionPhase::AwaitingInitialize, "initialized", false),
            Err(ErrorCode::NotInitialized)
        );
        assert_eq!(
            admit(ConnectionPhase::AwaitingInitialize, "task/read", false),
            Err(ErrorCode::NotInitialized)
        );
        assert_eq!(ErrorCode::NotInitialized.code(), -32002);
    }

    #[test]
    fn admit_rejects_second_initialize_with_already_initialized() {
        assert_eq!(
            admit(ConnectionPhase::AwaitingInitialize, "initialize", false),
            Ok(())
        );
        assert_eq!(
            admit(ConnectionPhase::Ready, "initialize", false),
            Err(ErrorCode::AlreadyInitialized)
        );
        assert_eq!(ErrorCode::AlreadyInitialized.code(), -32003);
    }

    #[test]
    fn complete_initialize_rejects_protocol_version_2_with_supported_list() {
        let params = sample_init_params(2, false);
        let err = complete_initialize(ConnectionPhase::AwaitingInitialize, &params, "0.1.0")
            .expect_err("protocolVersion 2 must be rejected");
        assert_eq!(err.code, ErrorCode::UnsupportedProtocolVersion.code());
        assert_eq!(err.code, -32004);
        assert_eq!(err.data, Some(json!({ "supported": [1] })));
    }

    #[test]
    fn complete_initialize_accepts_protocol_version_1_and_transitions_to_ready() {
        let params = sample_init_params(1, false);
        let (phase, result) =
            complete_initialize(ConnectionPhase::AwaitingInitialize, &params, "0.1.0")
                .expect("protocolVersion 1 must succeed");
        assert_eq!(phase, ConnectionPhase::Ready);
        assert_eq!(result.protocol_version, 1);
        assert_eq!(result.server_info.name, "runlark");
        assert_eq!(result.server_info.version, "0.1.0");
    }

    #[test]
    fn admit_rejects_experimental_method_without_opt_in() {
        let exp = MethodRef::experimental("run/trace");
        assert_eq!(
            admit(ConnectionPhase::Ready, exp, false),
            Err(ErrorCode::ExperimentalApiRequired)
        );
        assert_eq!(ErrorCode::ExperimentalApiRequired.code(), -32005);
        assert_eq!(admit(ConnectionPhase::Ready, exp, true), Ok(()));
    }
}
