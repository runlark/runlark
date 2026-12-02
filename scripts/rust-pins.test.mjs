// Runs scripts/rust-pins.mjs against fixture Cargo workspaces: `node --test scripts/rust-pins.test.mjs`.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { parseToml } from "./toml.mjs";

const REPO_ROOT = fileURLToPath(new URL("../", import.meta.url));
const SCRIPT = join(dirname(fileURLToPath(import.meta.url)), "rust-pins.mjs");
const ENV = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !key.startsWith("GIT_")),
);
const roots = [];

after(() => {
    for (const root of roots) {
        rmSync(root, { recursive: true, force: true });
    }
});

const runPins = (cwd, extraEnv = {}) => {
    const result = spawnSync(process.execPath, [SCRIPT], {
        cwd,
        env: { ...ENV, ...extraEnv },
        encoding: "utf8",
    });

    if (result.error) {
        throw result.error;
    }

    return result;
};

const makeWorkspace = (files) => {
    const root = mkdtempSync(join(tmpdir(), "rust-pins-"));

    roots.push(root);

    for (const [relPath, content] of Object.entries(files)) {
        const fullPath = join(root, relPath);

        mkdirSync(dirname(fullPath), { recursive: true });
        writeFileSync(fullPath, content);
    }

    return root;
};

const baseMemberSrc = "pub fn ok() -> bool { true }\n";

test("passes on the repository workspace and is listed once in just --dry-run lint", () => {
    const check = runPins(REPO_ROOT);

    assert.equal(check.status, 0, check.stderr);

    const tmp = mkdtempSync(join(tmpdir(), "rust-pins-just-"));

    roots.push(tmp);
    writeFileSync(join(tmp, "empty-global.toml"), "");

    const justBin = execFileSync("mise", ["which", "just"], {
        cwd: REPO_ROOT,
        env: {
            ...ENV,
            MISE_CONFIG_FILE: join(tmp, "empty-global.toml"),
            MISE_TRUSTED_CONFIG_PATHS: REPO_ROOT,
        },
        encoding: "utf8",
        stdio: ["ignore", "pipe", "pipe"],
    }).trim();
    const dryRun = spawnSync(justBin, ["--dry-run", "lint"], {
        cwd: REPO_ROOT,
        env: ENV,
        encoding: "utf8",
    });

    assert.equal(dryRun.status, 0, dryRun.stderr);
    const matches = dryRun.stderr
        .split("\n")
        .map((line) => line.trim())
        .filter((line) => line === "node scripts/rust-pins.mjs");

    assert.equal(matches.length, 1, `expected 1 rust-pins invocation, got: ${dryRun.stderr}`);
});

test("workspace registry dependencies require exact =x.y.z or =x.y.z-prerelease pins", () => {
    const passing = makeWorkspace({
        "Cargo.toml": [
            "[workspace]",
            'resolver = "3"',
            'members = ["crates/alpha"]',
            "",
            "[workspace.dependencies]",
            'serde = "=1.0.229"',
            'rc-crate = { version = "=1.0.0-rc.1", default-features = false }',
            "",
        ].join("\n"),
        "crates/alpha/Cargo.toml": [
            "[package]",
            'name = "alpha"',
            'version = "0.1.0"',
            'edition = "2024"',
            "",
            "[dependencies]",
            "serde.workspace = true",
            "rc-crate = { workspace = true }",
            "",
        ].join("\n"),
        "crates/alpha/src/lib.rs": baseMemberSrc,
    });

    assert.equal(runPins(passing).status, 0);

    for (const badReq of ["1.0", "1.0.229", "^1.0.229", "~1.0", ">=1"]) {
        const failing = makeWorkspace({
            "Cargo.toml": [
                "[workspace]",
                'resolver = "3"',
                'members = ["crates/alpha"]',
                "",
                "[workspace.dependencies]",
                `serde = "${badReq}"`,
                "",
            ].join("\n"),
            "crates/alpha/Cargo.toml": [
                "[package]",
                'name = "alpha"',
                'version = "0.1.0"',
                'edition = "2024"',
                "",
                "[dependencies]",
                "serde.workspace = true",
                "",
            ].join("\n"),
            "crates/alpha/src/lib.rs": baseMemberSrc,
        });
        const result = runPins(failing);

        assert.equal(result.status, 1, `expected exit 1 for ${badReq}`);
        assert.match(result.stderr, /serde/);
        assert.match(result.stderr, /alpha/);
        assert.match(result.stderr, /Cargo\.toml/);
    }
});

test("uninherited unpinned workspace dependency in root Cargo.toml also fails", () => {
    const failing = makeWorkspace({
        "Cargo.toml": [
            "[workspace]",
            'resolver = "3"',
            'members = ["crates/alpha"]',
            "",
            "[workspace.dependencies]",
            'unused-caret = "1.2.3"',
            "",
        ].join("\n"),
        "crates/alpha/Cargo.toml": [
            "[package]",
            'name = "alpha"',
            'version = "0.1.0"',
            'edition = "2024"',
            "",
        ].join("\n"),
        "crates/alpha/src/lib.rs": baseMemberSrc,
    });
    const result = runPins(failing);

    assert.equal(result.status, 1);
    assert.match(result.stderr, /unused-caret/);
    assert.match(result.stderr, /Cargo\.toml/);
});

test("member declaring an inline registry dependency without workspace = true fails", () => {
    const sections = [
        "[dependencies]",
        "[dev-dependencies]",
        "[build-dependencies]",
        "[target.'cfg(unix)'.dependencies]",
    ];

    for (const section of sections) {
        const failing = makeWorkspace({
            "Cargo.toml": [
                "[workspace]",
                'resolver = "3"',
                'members = ["crates/member-a"]',
                "",
                "[workspace.dependencies]",
                'tokio = "=1.54.1"',
                "",
            ].join("\n"),
            "crates/member-a/Cargo.toml": [
                "[package]",
                'name = "member-a"',
                'version = "0.1.0"',
                'edition = "2024"',
                "",
                section,
                'tokio = "=1.54.1"',
                "",
            ].join("\n"),
            "crates/member-a/src/lib.rs": baseMemberSrc,
        });
        const result = runPins(failing);

        assert.equal(result.status, 1, `expected exit 1 for inline dep in ${section}`);
        assert.match(result.stderr, /member-a/);
        assert.match(result.stderr, /tokio/);
        assert.match(result.stderr, /crates\/member-a\/Cargo\.toml/);
    }

    const subtableFailing = makeWorkspace({
        "Cargo.toml": ['[workspace]\nresolver = "3"\nmembers = ["crates/member-a"]\n'].join(""),
        "crates/member-a/Cargo.toml": [
            "[package]",
            'name = "member-a"',
            'version = "0.1.0"',
            'edition = "2024"',
            "",
            "[dependencies.tokio]",
            'version = "=1.54.1"',
            'features = ["rt"]',
            "",
        ].join("\n"),
        "crates/member-a/src/lib.rs": baseMemberSrc,
    });
    const subtableResult = runPins(subtableFailing);

    assert.equal(subtableResult.status, 1, subtableResult.stderr);
    assert.match(subtableResult.stderr, /crates\/member-a\/Cargo\.toml/);
    assert.match(subtableResult.stderr, /tokio/);
});

test("git dependencies require a 40-char lowercase hex rev and workspace path dependencies are ignored", () => {
    const rev = "0123456789abcdef0123456789abcdef01234567";
    const passing = makeWorkspace({
        "Cargo.toml": [
            "[workspace]",
            'resolver = "3"',
            'members = ["crates/core", "crates/app"]',
            "",
            "[workspace.dependencies]",
            'core = { path = "crates/core", version = "0.1.0" }',
            `pinned-git = { git = "https://example.invalid/pinned.git", rev = "${rev}" }`,
            "",
        ].join("\n"),
        "crates/core/Cargo.toml": [
            "[package]",
            'name = "core"',
            'version = "0.1.0"',
            'edition = "2024"',
            "",
        ].join("\n"),
        "crates/core/src/lib.rs": baseMemberSrc,
        "crates/app/Cargo.toml": [
            "[package]",
            'name = "app"',
            'version = "0.1.0"',
            'edition = "2024"',
            "",
            "[dependencies]",
            "core.workspace = true",
            "pinned-git.workspace = true",
            "",
        ].join("\n"),
        "crates/app/src/lib.rs": baseMemberSrc,
    });

    assert.equal(runPins(passing).status, 0);

    const invalidGitSpecs = [
        'git-dep = { git = "https://example.invalid/repo.git", branch = "main" }',
        'git-dep = { git = "https://example.invalid/repo.git", tag = "v1.0.0" }',
        'git-dep = { git = "https://example.invalid/repo.git" }',
        'git-dep = { git = "https://example.invalid/repo.git", rev = "0123456" }',
        'git-dep = { git = "https://example.invalid/repo.git", rev = "0123456789ABCDEF0123456789abcdef01234567" }',
    ];

    for (const spec of invalidGitSpecs) {
        const failing = makeWorkspace({
            "Cargo.toml": [
                "[workspace]",
                'resolver = "3"',
                'members = ["crates/app"]',
                "",
                "[workspace.dependencies]",
                spec,
                "",
            ].join("\n"),
            "crates/app/Cargo.toml": [
                "[package]",
                'name = "app"',
                'version = "0.1.0"',
                'edition = "2024"',
                "",
                "[dependencies]",
                "git-dep.workspace = true",
                "",
            ].join("\n"),
            "crates/app/src/lib.rs": baseMemberSrc,
        });
        const result = runPins(failing);

        assert.equal(result.status, 1, `expected exit 1 for ${spec}`);
        assert.match(result.stderr, /git-dep/);
        assert.match(result.stderr, /app/);
        assert.match(result.stderr, /Cargo\.toml/);
    }
});

test("passes under kernel network isolation (unshare -rn)", (t) => {
    const probe = spawnSync("unshare", ["-rn", "true"], {
        cwd: REPO_ROOT,
        env: ENV,
        encoding: "utf8",
    });

    if (probe.error) {
        t.skip(`unshare binary unavailable: ${probe.error.message}`);
        return;
    }
    if (probe.status !== 0) {
        t.skip(`unshare -rn not permitted in this environment: ${probe.stderr.trim()}`);
        return;
    }

    const isolated = spawnSync("unshare", ["-rn", process.execPath, SCRIPT], {
        cwd: REPO_ROOT,
        env: ENV,
        encoding: "utf8",
    });

    assert.equal(isolated.error, undefined);
    assert.equal(isolated.status, 0, `rust-pins failed under unshare -rn: ${isolated.stderr}`);
});

test("exits 1 cleanly when cargo is missing and parses multiline/literal TOML constructs", () => {
    const missingCargo = runPins(REPO_ROOT, { PATH: "" });

    assert.equal(missingCargo.status, 1);
    assert.match(missingCargo.stderr, /cargo metadata failed:/);
    assert.doesNotMatch(missingCargo.stderr, /Unhandled|throw/i);

    const doc = parseToml(
        [
            "\uFEFF# leading comment",
            "[[bin]]",
            'name = "demo"',
            'desc = """',
            "hello \\u0041 \\",
            '  world"""',
            "lit = '''raw 'quotes' ok'''",
            "[target.'cfg(unix)'.dependencies]",
            'serde = { workspace = true, features = ["derive"] }',
            "",
        ].join("\n"),
        "Cargo.toml",
    );

    assert.equal(doc.bin[0].name, "demo");
    assert.equal(doc.bin[0].desc, "hello A world");
    assert.equal(doc.bin[0].lit, "raw 'quotes' ok");
    assert.equal(doc.target["cfg(unix)"].dependencies.serde.workspace, true);
});
