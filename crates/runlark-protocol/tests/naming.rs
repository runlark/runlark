use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const AVOIDED_GLOSSARY_WORDS: &[&str] = &[
    "api",
    "rest",
    "endpoint",
    "ticket",
    "card",
    "job",
    "hotfix",
    "workspace",
    "repo",
    "lane",
    "approval",
    "cancelled",
    "killed",
    "crashed",
    "author",
];

const FORBIDDEN_PARAMS_ACTOR_FIELDS: &[&str] =
    &["actor", "actorId", "actorName", "userId", "author"];

fn is_camel_case_ident(ident: &str) -> bool {
    let mut chars = ident.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase() && chars.all(|ch| ch.is_ascii_alphanumeric())
}

fn is_letters_camel_segment(segment: &str) -> bool {
    let mut chars = segment.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase() && chars.all(|ch| ch.is_ascii_alphabetic())
}

fn split_camel_words(ident: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for ch in ident.chars() {
        if ch.is_ascii_uppercase() && !current.is_empty() {
            words.push(current.to_ascii_lowercase());
            current.clear();
        }
        current.push(ch);
    }
    if !current.is_empty() {
        words.push(current.to_ascii_lowercase());
    }
    words
}

fn contains_avoided_glossary_word(
    ident: &str,
    allow_experimental_api: bool,
) -> Option<&'static str> {
    if allow_experimental_api && ident == "experimentalApi" {
        return None;
    }
    let words = split_camel_words(ident);
    AVOIDED_GLOSSARY_WORDS
        .iter()
        .copied()
        .find(|avoided| words.iter().any(|word| word == avoided))
}

fn is_valid_method_name(method: &str) -> bool {
    if method == "initialize" || method == "initialized" {
        return true;
    }
    let segments: Vec<&str> = method.split('/').collect();
    segments.len() >= 2 && segments.iter().all(|seg| is_letters_camel_segment(seg))
}

fn validate_schema_node(
    file: &str,
    pointer: &str,
    node: &Value,
    is_params_schema: bool,
    violations: &mut Vec<String>,
) {
    let Some(obj) = node.as_object() else {
        return;
    };

    if let Some(enum_values) = obj.get("enum").and_then(Value::as_array) {
        for item in enum_values {
            if let Some(text) = item.as_str()
                && !is_camel_case_ident(text)
            {
                violations.push(format!(
                    "{file}{pointer}: enum value {text:?} is not camelCase"
                ));
            }
        }
    }

    if let Some(props) = obj.get("properties").and_then(Value::as_object) {
        for (prop_name, prop_schema) in props {
            let prop_ptr = format!("{pointer}/properties/{prop_name}");
            if !is_camel_case_ident(prop_name) {
                violations.push(format!(
                    "{file}{prop_ptr}: property {prop_name:?} is not camelCase"
                ));
            }
            if is_params_schema && FORBIDDEN_PARAMS_ACTOR_FIELDS.contains(&prop_name.as_str()) {
                violations.push(format!(
                    "{file}{prop_ptr}: params must not declare actor field {prop_name:?}"
                ));
            }
            if let Some(avoided) = contains_avoided_glossary_word(prop_name, true) {
                violations.push(format!(
                    "{file}{prop_ptr}: property {prop_name:?} uses avoided glossary term {avoided:?}"
                ));
            }
            validate_schema_node(file, &prop_ptr, prop_schema, is_params_schema, violations);
        }
    }

    if let Some(defs) = obj.get("$defs").and_then(Value::as_object) {
        for (def_name, def_schema) in defs {
            let def_ptr = format!("{pointer}/$defs/{def_name}");
            validate_schema_node(file, &def_ptr, def_schema, is_params_schema, violations);
        }
    }

    for keyword in ["allOf", "anyOf", "oneOf", "prefixItems"] {
        if let Some(arr) = obj.get(keyword).and_then(Value::as_array) {
            for (idx, sub) in arr.iter().enumerate() {
                let sub_ptr = format!("{pointer}/{keyword}/{idx}");
                validate_schema_node(file, &sub_ptr, sub, is_params_schema, violations);
            }
        }
    }

    for keyword in ["items", "additionalProperties", "not"] {
        if let Some(sub) = obj.get(keyword) {
            let sub_ptr = format!("{pointer}/{keyword}");
            validate_schema_node(file, &sub_ptr, sub, is_params_schema, violations);
        }
    }
}

fn validate_protocol_schemas(
    type_schemas: &BTreeMap<String, Value>,
    methods_doc: &Value,
) -> Vec<String> {
    let mut violations = Vec::new();
    let mut params_types = BTreeSet::new();

    let Some(methods) = methods_doc.get("methods").and_then(Value::as_array) else {
        violations.push("methods.json: missing 'methods' array".to_string());
        return violations;
    };

    for (idx, entry) in methods.iter().enumerate() {
        let Some(method) = entry.get("method").and_then(Value::as_str) else {
            violations.push(format!("methods.json[{idx}]: missing string 'method'"));
            continue;
        };
        if !is_valid_method_name(method) {
            violations.push(format!(
                "methods.json[{idx}]: invalid method name {method:?}"
            ));
        }
        for segment in method.split('/') {
            if let Some(avoided) = contains_avoided_glossary_word(segment, false) {
                violations.push(format!(
                    "methods.json[{idx}]: method {method:?} uses avoided glossary term {avoided:?}"
                ));
            }
        }
        if let Some(params_type) = entry.get("paramsType").and_then(Value::as_str) {
            params_types.insert(params_type.to_string());
            if !type_schemas.contains_key(params_type) {
                violations.push(format!(
                    "methods.json[{idx}]: paramsType {params_type:?} has no schema file"
                ));
            }
        }
    }

    validate_schema_node("methods.json", "", methods_doc, false, &mut violations);

    for (type_name, schema) in type_schemas {
        let is_params = params_types.contains(type_name) || type_name.ends_with("Params");
        validate_schema_node(
            &format!("{type_name}.json"),
            "",
            schema,
            is_params,
            &mut violations,
        );
    }

    violations
}

#[test]
fn committed_json_schemas_follow_naming_and_actor_rules() {
    let json_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("schema/json");
    assert!(
        json_dir.is_dir(),
        "missing {}; run: just protocol-schema",
        json_dir.display()
    );

    let mut type_schemas = BTreeMap::new();
    let mut methods_doc: Option<Value> = None;

    for entry in fs::read_dir(&json_dir).expect("read schema/json") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("file stem")
            .to_string();
        let value: Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read json schema file"))
                .expect("parse json schema file");
        if stem == "methods" {
            methods_doc = Some(value);
        } else {
            type_schemas.insert(stem, value);
        }
    }

    let methods_doc = methods_doc.expect("schema/json/methods.json must exist");
    assert!(!type_schemas.is_empty(), "expected generated type schemas");

    let violations = validate_protocol_schemas(&type_schemas, &methods_doc);
    assert!(
        violations.is_empty(),
        "protocol schema naming violations:\n  {}",
        violations.join("\n  ")
    );
}

#[test]
fn validator_rejects_pascal_enum_snake_property_bad_method_and_actor_param() {
    let bad_schemas = BTreeMap::from([
        (
            "SampleStatus".to_string(),
            json!({
                "type": "string",
                "enum": ["queued", "WaitingForApproval"]
            }),
        ),
        (
            "SampleParams".to_string(),
            json!({
                "type": "object",
                "properties": {
                    "protocol_version": { "type": "integer" },
                    "actor": { "type": "string" }
                }
            }),
        ),
    ]);
    let bad_methods = json!({
        "methods": [
            {
                "method": "Task/Create",
                "direction": "clientRequest",
                "paramsType": "SampleParams",
                "resultType": null,
                "experimental": false
            }
        ]
    });

    let violations = validate_protocol_schemas(&bad_schemas, &bad_methods);
    assert!(
        violations.iter().any(|v| v.contains("WaitingForApproval")),
        "must reject PascalCase enum value: {violations:?}"
    );
    assert!(
        violations.iter().any(|v| v.contains("protocol_version")),
        "must reject snake_case property: {violations:?}"
    );
    assert!(
        violations.iter().any(|v| v.contains("Task/Create")),
        "must reject malformed method name: {violations:?}"
    );
    assert!(
        violations
            .iter()
            .any(|v| v.contains("actor field \"actor\"")),
        "must reject actor params field: {violations:?}"
    );
}
