use crate::jsonrpc::ErrorObject;
use crate::v1::{InitializeParams, InitializeResult, InitializedParams};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// Direction of a JSON-RPC 2.0 message on the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum MethodDirection {
    ClientRequest,
    ClientNotification,
    ServerRequest,
    ServerNotification,
}

/// Static metadata entry for a single registered protocol method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodDescriptor {
    pub method: &'static str,
    pub direction: MethodDirection,
    pub params_type: &'static str,
    pub result_type: Option<&'static str>,
    pub experimental: bool,
}

/// Owned schema representation of [`MethodDescriptor`] for JSON Schema / TypeScript export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MethodMetadata {
    pub method: String,
    pub direction: MethodDirection,
    pub params_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", ts(optional = nullable))]
    pub result_type: Option<String>,
    pub experimental: bool,
}

fn deserialize_params<T: DeserializeOwned>(params: Option<&RawValue>) -> Result<T, ErrorObject> {
    let raw_json = params.map_or("{}", RawValue::get);
    let mut de = serde_json::Deserializer::from_str(raw_json);
    serde_path_to_error::deserialize(&mut de)
        .map_err(|err| ErrorObject::invalid_params_from_serde(&err))
}

macro_rules! define_request_table {
    (
        $(#[$meta:meta])*
        $enum_name:ident,
        $const_name:ident,
        $direction:expr,
        {
            $(
                $method_str:literal => $variant:ident ( $params_ty:ty ) -> $result_ty:ty [experimental = $exp:literal]
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $enum_name {
            $(
                $variant($params_ty),
            )*
        }

        impl $enum_name {
            /// Returns the wire method name for this request.
            #[must_use]
            pub const fn method(&self) -> &'static str {
                match *self {
                    $(
                        Self::$variant(_) => $method_str,
                    )*
                }
            }

            /// Returns whether this request requires `capabilities.experimentalApi`.
            #[must_use]
            pub const fn is_experimental(&self) -> bool {
                match *self {
                    $(
                        Self::$variant(_) => $exp,
                    )*
                }
            }

            /// Decodes raw JSON-RPC parameters into a typed request variant for `method`.
            ///
            /// # Errors
            /// Returns `-32601` for unknown methods and `-32602` when parameters fail validation.
            pub fn parse(method: &str, params: Option<&RawValue>) -> Result<Self, ErrorObject> {
                let _ = params;
                match method {
                    $(
                        $method_str => {
                            let _: Option<$result_ty> = None;
                            deserialize_params::<$params_ty>(params).map(Self::$variant)
                        }
                    )*
                    _ => Err(ErrorObject::method_not_found(method)),
                }
            }
        }

        const $const_name: &[MethodDescriptor] = &[
            $(
                MethodDescriptor {
                    method: $method_str,
                    direction: $direction,
                    params_type: stringify!($params_ty),
                    result_type: Some(stringify!($result_ty)),
                    experimental: $exp,
                },
            )*
        ];
    };
}

macro_rules! define_notification_table {
    (
        $(#[$meta:meta])*
        $enum_name:ident,
        $const_name:ident,
        $direction:expr,
        {
            $(
                $method_str:literal => $variant:ident ( $params_ty:ty ) [experimental = $exp:literal]
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $enum_name {
            $(
                $variant($params_ty),
            )*
        }

        impl $enum_name {
            /// Returns the wire method name for this notification.
            #[must_use]
            pub const fn method(&self) -> &'static str {
                match *self {
                    $(
                        Self::$variant(_) => $method_str,
                    )*
                }
            }

            /// Returns whether this notification requires `capabilities.experimentalApi`.
            #[must_use]
            pub const fn is_experimental(&self) -> bool {
                match *self {
                    $(
                        Self::$variant(_) => $exp,
                    )*
                }
            }

            /// Decodes raw JSON-RPC parameters into a typed notification variant for `method`.
            ///
            /// # Errors
            /// Returns `-32601` for unknown methods and `-32602` when parameters fail validation.
            pub fn parse(method: &str, params: Option<&RawValue>) -> Result<Self, ErrorObject> {
                let _ = params;
                match method {
                    $(
                        $method_str => deserialize_params::<$params_ty>(params).map(Self::$variant),
                    )*
                    _ => Err(ErrorObject::method_not_found(method)),
                }
            }
        }

        const $const_name: &[MethodDescriptor] = &[
            $(
                MethodDescriptor {
                    method: $method_str,
                    direction: $direction,
                    params_type: stringify!($params_ty),
                    result_type: None,
                    experimental: $exp,
                },
            )*
        ];
    };
}

define_request_table!(
    /// Typed client-to-server request enum generated from the client request table.
    ClientRequest,
    CLIENT_REQUEST_METHODS,
    MethodDirection::ClientRequest,
    {
        "initialize" => Initialize(InitializeParams) -> InitializeResult [experimental = false],
    }
);

define_notification_table!(
    /// Typed client-to-server notification enum generated from the client notification table.
    ClientNotification,
    CLIENT_NOTIFICATION_METHODS,
    MethodDirection::ClientNotification,
    {
        "initialized" => Initialized(InitializedParams) [experimental = false],
    }
);

define_request_table!(
    /// Typed server-to-client request enum generated from the server request table.
    ServerRequest,
    SERVER_REQUEST_METHODS,
    MethodDirection::ServerRequest,
    {}
);

define_notification_table!(
    /// Typed server-to-client notification enum generated from the server notification table.
    ServerNotification,
    SERVER_NOTIFICATION_METHODS,
    MethodDirection::ServerNotification,
    {}
);

const fn count_all_methods() -> usize {
    CLIENT_REQUEST_METHODS.len()
        + CLIENT_NOTIFICATION_METHODS.len()
        + SERVER_REQUEST_METHODS.len()
        + SERVER_NOTIFICATION_METHODS.len()
}

const fn build_all_methods<const N: usize>() -> [MethodDescriptor; N] {
    let empty = MethodDescriptor {
        method: "",
        direction: MethodDirection::ClientRequest,
        params_type: "",
        result_type: None,
        experimental: false,
    };
    let mut out = [empty; N];
    let mut idx = 0;

    let tables = [
        CLIENT_REQUEST_METHODS,
        CLIENT_NOTIFICATION_METHODS,
        SERVER_REQUEST_METHODS,
        SERVER_NOTIFICATION_METHODS,
    ];
    let mut t = 0;
    while t < tables.len() {
        let slice = tables[t];
        let mut i = 0;
        while i < slice.len() {
            out[idx] = slice[i];
            idx += 1;
            i += 1;
        }
        t += 1;
    }
    out
}

const ALL_METHODS_ARRAY: [MethodDescriptor; count_all_methods()] = build_all_methods();

/// Canonical registry of all protocol methods across all four directions.
pub const METHODS: &[MethodDescriptor] = &ALL_METHODS_ARRAY;

/// Looks up a method descriptor by exact wire name.
#[must_use]
pub fn lookup_method(method: &str) -> Option<&'static MethodDescriptor> {
    METHODS.iter().find(|entry| entry.method == method)
}
