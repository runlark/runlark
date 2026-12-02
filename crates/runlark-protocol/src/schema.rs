/// Relative directory under `crates/runlark-protocol` containing exported schema artifacts.
pub const SCHEMA_DIR: &str = "schema";

#[cfg(feature = "schema")]
mod imp {
    use crate::error::{
        ApplicationErrorData, ApplicationErrorKind, InvalidParamsData,
        UnsupportedProtocolVersionData,
    };
    use crate::jsonrpc::{
        ErrorObject, ErrorResponse, JsonRpcVersion, Notification, Request, RequestId, Response,
        SuccessResponse,
    };
    use crate::registry::{METHODS, MethodDescriptor, MethodDirection, MethodMetadata};
    use crate::secret::Secret;
    use crate::v1::{
        ClientCapabilities, ClientInfo, CommandId, CommandReceipt, InitializeParams,
        InitializeResult, InitializedParams, PROTOCOL_VERSION_V1, SUPPORTED_PROTOCOL_VERSIONS,
        ServerInfo,
    };
    use schemars::JsonSchema;
    use schemars::generate::SchemaSettings;
    use serde::Serialize;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    use ts_rs::{Config, TS};

    const TSCONFIG_JSON: &str = "{\n  \"compilerOptions\": {\n    \"target\": \"ES2022\",\n    \"module\": \"ESNext\",\n    \"moduleResolution\": \"bundler\",\n    \"strict\": true,\n    \"noEmit\": true\n  },\n  \"include\": [\n    \"./**/*.ts\"\n  ]\n}\n";

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct MethodsDocument<'a> {
        protocol_version: u32,
        supported_versions: &'a [u32],
        methods: &'a [MethodDescriptor],
    }

    fn tighten_integer_bounds(node: &mut Value) {
        match node {
            Value::Object(map) => {
                if let Some(format) = map.get("format").and_then(Value::as_str) {
                    match format {
                        "uint32" => {
                            map.entry("minimum").or_insert_with(|| json!(0));
                            map.entry("maximum")
                                .or_insert_with(|| json!(u64::from(u32::MAX)));
                        }
                        "int32" => {
                            map.entry("minimum")
                                .or_insert_with(|| json!(i64::from(i32::MIN)));
                            map.entry("maximum")
                                .or_insert_with(|| json!(i64::from(i32::MAX)));
                        }
                        "uint64" => {
                            map.entry("minimum").or_insert_with(|| json!(0));
                            map.entry("maximum").or_insert_with(|| json!(u64::MAX));
                        }
                        "int64" => {
                            map.entry("minimum").or_insert_with(|| json!(i64::MIN));
                            map.entry("maximum").or_insert_with(|| json!(i64::MAX));
                        }
                        _ => {}
                    }
                }
                for child in map.values_mut() {
                    tighten_integer_bounds(child);
                }
            }
            Value::Array(items) => {
                for child in items {
                    tighten_integer_bounds(child);
                }
            }
            _ => {}
        }
    }

    fn render_json_schema<T: JsonSchema>() -> String {
        let schema = SchemaSettings::draft2020_12()
            .into_generator()
            .into_root_schema_for::<T>();
        let mut value = serde_json::to_value(&schema).expect("convert JSON Schema to Value");
        tighten_integer_bounds(&mut value);
        let mut json = serde_json::to_string_pretty(&value).expect("serialize JSON Schema");
        json.push('\n');
        json
    }

    fn render_ts_file<T: TS + 'static>(cfg: &Config) -> String {
        <T as TS>::export_to_string(cfg).expect("render TypeScript binding")
    }

    macro_rules! render_schema_types {
        ($files:ident, $ts_cfg:ident, $ts_names:ident, [ $( $ty:ty ),* $(,)? ]) => {
            $(
                {
                    let name = stringify!($ty);
                    $files.insert(format!("json/{name}.json"), render_json_schema::<$ty>());
                    $files.insert(format!("ts/{name}.ts"), render_ts_file::<$ty>(&$ts_cfg));
                    $ts_names.push(name);
                }
            )*
        };
    }

    /// Renders all JSON Schema and TypeScript contract artifacts deterministically into memory.
    ///
    /// Keys are relative paths under `crates/runlark-protocol/schema/` (including
    /// `"json/<Type>.json"`, `"json/methods.json"`, `"ts/<Type>.ts"`, `"ts/index.ts"`, and
    /// `"ts/tsconfig.json"`).
    ///
    /// # Panics
    /// Panics if `schemars`, `ts-rs`, or `serde_json` fails to serialize a static protocol type.
    #[must_use]
    pub fn render_all() -> BTreeMap<String, String> {
        let mut files = BTreeMap::new();
        let ts_cfg = Config::new().with_large_int("number");
        let mut ts_names: Vec<&'static str> = Vec::new();

        render_schema_types!(
            files,
            ts_cfg,
            ts_names,
            [
                ApplicationErrorData,
                ApplicationErrorKind,
                ClientCapabilities,
                ClientInfo,
                CommandId,
                CommandReceipt,
                ErrorObject,
                ErrorResponse,
                InitializeParams,
                InitializeResult,
                InitializedParams,
                InvalidParamsData,
                JsonRpcVersion,
                MethodDirection,
                MethodMetadata,
                Notification,
                Request,
                RequestId,
                Response,
                Secret,
                ServerInfo,
                SuccessResponse,
                UnsupportedProtocolVersionData,
            ]
        );

        let methods_doc = MethodsDocument {
            protocol_version: PROTOCOL_VERSION_V1,
            supported_versions: SUPPORTED_PROTOCOL_VERSIONS,
            methods: METHODS,
        };
        let mut methods_json =
            serde_json::to_string_pretty(&methods_doc).expect("serialize methods.json");
        methods_json.push('\n');
        files.insert("json/methods.json".to_string(), methods_json);

        let header_line = files
            .get("ts/InitializeParams.ts")
            .and_then(|content| content.lines().next())
            .expect("ts-rs header comment");

        ts_names.sort_unstable();
        let mut index_ts = String::new();
        index_ts.push_str(header_line);
        index_ts.push('\n');
        for name in ts_names {
            index_ts.push_str("export type { ");
            index_ts.push_str(name);
            index_ts.push_str(" } from \"./");
            index_ts.push_str(name);
            index_ts.push_str("\";\n");
        }
        files.insert("ts/index.ts".to_string(), index_ts);
        files.insert("ts/tsconfig.json".to_string(), TSCONFIG_JSON.to_string());

        files
    }
}

#[cfg(feature = "schema")]
pub use imp::render_all;
