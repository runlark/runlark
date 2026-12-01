//! JSON-RPC 2.0 v1 wire protocol contracts, handshake state machine, and schema export.

pub mod error;
pub mod handshake;
pub mod jsonrpc;
pub mod registry;
pub mod schema;
pub mod secret;
pub mod v1;

pub use error::{
    ApplicationErrorData, ApplicationErrorKind, ErrorCode, InvalidParamsData,
    UnsupportedProtocolVersionData,
};
pub use handshake::{ConnectionPhase, MethodRef, admit, complete_initialize};
pub use jsonrpc::{
    ErrorObject, ErrorResponse, JSONRPC_VERSION, JsonRpcVersion, Message, Notification, Request,
    RequestId, Response, SuccessResponse,
};
pub use registry::{
    ClientNotification, ClientRequest, METHODS, MethodDescriptor, MethodDirection, MethodMetadata,
    ServerNotification, ServerRequest, lookup_method,
};
pub use secret::Secret;
pub use v1::{
    ClientCapabilities, ClientInfo, CommandId, CommandReceipt, InitializeParams, InitializeResult,
    InitializedParams, PROTOCOL_VERSION_V1, SUPPORTED_PROTOCOL_VERSIONS, ServerInfo,
};
