#![cfg(feature = "schema")]

use runlark_protocol::schema::render_all;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn collect_actual_files(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if !root.exists() {
        return out;
    }
    visit_dir(root, root, &mut out);
    out
}

fn visit_dir(root: &Path, current: &Path, out: &mut BTreeMap<String, String>) {
    let mut entries: Vec<_> = fs::read_dir(current)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", current.display()))
        .map(|entry| entry.expect("dir entry"))
        .collect();
    entries.sort_by_key(fs::DirEntry::file_name);

    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            visit_dir(root, &path, out);
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .expect("relative path")
                .to_string_lossy()
                .replace('\\', "/");
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
            out.insert(rel, content);
        }
    }
}

fn diff_trees(
    expected: &BTreeMap<String, String>,
    actual: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut diffs = Vec::new();
    for (rel, exp_content) in expected {
        match actual.get(rel) {
            None => diffs.push(format!("missing: crates/runlark-protocol/schema/{rel}")),
            Some(act_content) if act_content != exp_content => {
                diffs.push(format!("changed: crates/runlark-protocol/schema/{rel}"));
            }
            Some(_) => {}
        }
    }
    for rel in actual.keys() {
        if !expected.contains_key(rel) {
            diffs.push(format!("extra: crates/runlark-protocol/schema/{rel}"));
        }
    }
    diffs
}

fn write_tree(root: &Path, expected: &BTreeMap<String, String>) {
    let actual = collect_actual_files(root);
    for stale_rel in actual.keys() {
        if !expected.contains_key(stale_rel) {
            let stale_path = root.join(stale_rel);
            fs::remove_file(&stale_path).unwrap_or_else(|err| {
                panic!("failed to remove stale {}: {err}", stale_path.display())
            });
        }
    }
    for (rel, content) in expected {
        let full = root.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)
                .unwrap_or_else(|err| panic!("failed to create {}: {err}", parent.display()));
        }
        fs::write(&full, content)
            .unwrap_or_else(|err| panic!("failed to write {}: {err}", full.display()));
    }
}

#[test]
fn committed_schema_matches_rust_protocol_definitions() {
    let expected = render_all();
    assert!(
        expected.contains_key("json/InitializeParams.json"),
        "render_all must generate json/InitializeParams.json"
    );
    assert!(
        expected.contains_key("json/methods.json"),
        "render_all must generate json/methods.json"
    );
    assert!(
        expected.contains_key("ts/InitializeParams.ts"),
        "render_all must generate ts/InitializeParams.ts"
    );
    assert!(
        expected.contains_key("ts/index.ts"),
        "render_all must generate ts/index.ts"
    );

    let schema_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("schema");
    if std::env::var("RUNLARK_UPDATE_SCHEMA").as_deref() == Ok("1") {
        write_tree(&schema_root, &expected);
        return;
    }

    let actual = collect_actual_files(&schema_root);
    let diffs = diff_trees(&expected, &actual);
    assert!(
        diffs.is_empty(),
        "protocol schema drift detected:\n  {}\nrun: just protocol-schema",
        diffs.join("\n  ")
    );
}

#[test]
fn diff_trees_reports_missing_changed_and_extra_files() {
    let expected = BTreeMap::from([
        (
            "json/InitializeParams.json".to_string(),
            "{\n}\n".to_string(),
        ),
        ("ts/index.ts".to_string(), "// @generated\n".to_string()),
    ]);
    let actual = BTreeMap::from([
        (
            "json/InitializeParams.json".to_string(),
            "{\n  \"drifted\": true\n}\n".to_string(),
        ),
        ("json/Stale.json".to_string(), "{}\n".to_string()),
    ]);
    let diffs = diff_trees(&expected, &actual);
    assert_eq!(
        diffs,
        vec![
            "changed: crates/runlark-protocol/schema/json/InitializeParams.json",
            "missing: crates/runlark-protocol/schema/ts/index.ts",
            "extra: crates/runlark-protocol/schema/json/Stale.json",
        ]
    );
}
