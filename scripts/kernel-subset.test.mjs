import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const repoRoot = fileURLToPath(new URL("..", import.meta.url));
const script = fileURLToPath(new URL("./kernel-subset.mjs", import.meta.url));
const justfile = fileURLToPath(new URL("../justfile", import.meta.url));

const runOnFixture = (files, useJust = false) => {
    const cwd = mkdtempSync(join(tmpdir(), "runlark-kernel-subset-"));

    try {
        execFileSync("git", ["init", "--quiet"], { cwd });
        copyFileSync(justfile, join(cwd, "justfile"));
        mkdirSync(join(cwd, "scripts"), { recursive: true });
        copyFileSync(script, join(cwd, "scripts", "kernel-subset.mjs"));

        for (const [path, source] of Object.entries(files)) {
            mkdirSync(dirname(join(cwd, path)), { recursive: true });
            writeFileSync(join(cwd, path), source);
        }

        execFileSync("git", ["add", "."], { cwd });

        if (useJust) {
            return spawnSync("just", ["lint-kernel"], { cwd, encoding: "utf8" });
        }
        return spawnSync(process.execPath, [script], { cwd, encoding: "utf8" });
    } finally {
        rmSync(cwd, { recursive: true, force: true });
    }
};

test("just lint includes lint-kernel recipe", () => {
    const dryRun = spawnSync("just", ["--dry-run", "lint"], { cwd: repoRoot, encoding: "utf8" });

    assert.equal(dryRun.status, 0, dryRun.stderr);
    assert.match(dryRun.stderr, /node scripts\/kernel-subset\.mjs/);
});

test("passes on the real repository kernel", () => {
    const result = spawnSync(process.execPath, [script], { cwd: repoRoot, encoding: "utf8" });

    assert.equal(result.status, 0, result.stderr);
});

test("passes on valid Aeneas-subset kernel code with comments and strings mentioning forbidden words", () => {
    const result = runOnFixture({
        "crates/runlark-domain/src/kernel/sample.rs": `
// Comments mentioning dyn, while, RefCell, serde, async fn must not trigger false positives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sample {
    Ready,
}

pub fn count_non_space(items: &[u8]) -> usize {
    let _note = "string literal with dyn RefCell while loop async fn serde";
    let mut count = 0;
    for byte in items {
        if *byte != b' ' {
            count += 1;
        }
    }
    count
}
`,
    });

    assert.equal(result.status, 0, result.stderr);
});

for (const [label, source] of [
    ["dyn trait object", "pub fn bad(_x: &dyn core::fmt::Debug) {}\n"],
    ["RefCell interior mutability", "use std::cell::RefCell;\npub struct Bad(RefCell<u32>);\n"],
    ["Cell interior mutability", "use core::cell::Cell;\npub struct Bad(Cell<u32>);\n"],
    ["Mutex interior mutability", "use std::sync::Mutex;\npub struct Bad(Mutex<u32>);\n"],
    ["AtomicU64", "use core::sync::atomic::AtomicU64;\npub struct Bad(AtomicU64);\n"],
    ["Rc shared ownership", "use std::rc::Rc;\npub struct Bad(Rc<u32>);\n"],
    ["Arc shared ownership", "use std::sync::Arc;\npub struct Bad(Arc<u32>);\n"],
    ["async fn", "pub async fn bad() -> u32 { 1 }\n"],
    ["unsafe block", "pub fn bad() { unsafe {} }\n"],
    ["while loop", "pub fn bad(mut n: u32) { while n > 0 { n -= 1; } }\n"],
    ["infinite loop", "pub fn bad() { loop { break; } }\n"],
    ["use serde", "use serde::Serialize;\npub struct Bad;\n"],
    ["#[derive(Serialize)]", "#[derive(Debug, Clone, Serialize)]\npub struct Bad;\n"],
    ["non-core derive Default", "#[derive(Debug, Default)]\npub struct Bad;\n"],
    ["stored fn pointer in struct", "pub struct Bad { pub hook: fn(u32) -> u32 }\n"],
    ["parent crate import outside kernel", "use crate::id::TaskId;\npub struct Bad(TaskId);\n"],
    [
        "system clock usage",
        "use std::time::SystemTime;\npub fn bad() { let _ = SystemTime::now(); }\n",
    ],
]) {
    test(`rejects forbidden construct in kernel file via just lint-kernel: ${label}`, () => {
        const result = runOnFixture(
            {
                "crates/runlark-domain/src/kernel/bad.rs": source,
            },
            true,
        );

        assert.equal(result.status, 1, `expected failure for ${label}, stdout=${result.stdout}`);
        assert.match(result.stderr, /kernel\/bad\.rs/);
    });
}
