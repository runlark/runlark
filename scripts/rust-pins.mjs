#!/usr/bin/env node
// Fails when any Rust registry dependency is not declared in [workspace.dependencies] with an
// exact =x.y.z pin and inherited via workspace = true, or when any git dependency lacks a 40-char
// lowercase hex rev. Runs offline with `cargo metadata --format-version 1 --no-deps --offline`.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";

const EXACT_VERSION_RE = /^=\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;
const GIT_REV_RE = /^[0-9a-f]{40}$/;
const DEP_TABLES = [
    "dependencies",
    "dev-dependencies",
    "build-dependencies",
    "dev_dependencies",
    "build_dependencies",
];

const isTable = (value) => typeof value === "object" && value !== null && !Array.isArray(value);

const parseToml = (source, fileLabel) => {
    let i = source.charCodeAt(0) === 0xfeff ? 1 : 0;
    const len = source.length;

    const fail = (msg) => {
        throw new Error(`${fileLabel}: ${msg} at offset ${i}`);
    };

    const skipWsAndComments = (allowNewlines) => {
        while (i < len) {
            const ch = source[i];

            if (ch === " " || ch === "\t" || (allowNewlines && (ch === "\n" || ch === "\r"))) {
                i += 1;
            } else if (ch === "#") {
                while (i < len && source[i] !== "\n") {
                    i += 1;
                }
            } else {
                break;
            }
        }
    };

    const readBasicEscape = (multiline) => {
        i += 1;
        if (i >= len) {
            fail("unterminated escape sequence");
        }
        const esc = source[i];

        if (multiline && (esc === " " || esc === "\t" || esc === "\r" || esc === "\n")) {
            while (i < len && (source[i] === " " || source[i] === "\t")) {
                i += 1;
            }
            if (source[i] === "\r") {
                i += 1;
            }
            if (source[i] !== "\n") {
                fail("expected newline after line-ending backslash");
            }
            while (
                i < len &&
                (source[i] === " " ||
                    source[i] === "\t" ||
                    source[i] === "\r" ||
                    source[i] === "\n")
            ) {
                i += 1;
            }
            return "";
        }

        i += 1;
        switch (esc) {
            case '"':
            case "\\":
                return esc;
            case "b":
                return "\b";
            case "f":
                return "\f";
            case "n":
                return "\n";
            case "r":
                return "\r";
            case "t":
                return "\t";
            case "e":
                return "\x1b";
            case "u":
            case "U": {
                const digits = esc === "u" ? 4 : 8;
                const hex = source.slice(i, i + digits);

                if (hex.length !== digits || !/^[0-9A-Fa-f]+$/.test(hex)) {
                    fail("invalid unicode escape");
                }
                i += digits;
                return String.fromCodePoint(Number.parseInt(hex, 16));
            }
            default:
                fail(`unsupported escape \\${esc}`);
        }
    };

    const readString = () => {
        if (source.startsWith('"""', i)) {
            i += 3;
            if (source[i] === "\r" && source[i + 1] === "\n") {
                i += 2;
            } else if (source[i] === "\n") {
                i += 1;
            }
            let out = "";

            while (i < len) {
                if (source.startsWith('"""', i)) {
                    let quotes = 0;

                    while (source[i + quotes] === '"' && quotes < 5) {
                        quotes += 1;
                    }
                    out += '"'.repeat(quotes - 3);
                    i += quotes;
                    return out;
                }
                if (source[i] === "\\") {
                    out += readBasicEscape(true);
                } else {
                    out += source[i];
                    i += 1;
                }
            }
            fail("unterminated multiline basic string");
        }

        if (source.startsWith("'''", i)) {
            i += 3;
            if (source[i] === "\r" && source[i + 1] === "\n") {
                i += 2;
            } else if (source[i] === "\n") {
                i += 1;
            }
            let out = "";

            while (i < len) {
                if (source.startsWith("'''", i)) {
                    let quotes = 0;

                    while (source[i + quotes] === "'" && quotes < 5) {
                        quotes += 1;
                    }
                    out += "'".repeat(quotes - 3);
                    i += quotes;
                    return out;
                }
                out += source[i];
                i += 1;
            }
            fail("unterminated multiline literal string");
        }

        if (source[i] === '"') {
            i += 1;
            let out = "";

            while (i < len && source[i] !== "\n") {
                if (source[i] === '"') {
                    i += 1;
                    return out;
                }
                if (source[i] === "\\") {
                    out += readBasicEscape(false);
                } else {
                    out += source[i];
                    i += 1;
                }
            }
            fail("unterminated basic string");
        }

        if (source[i] === "'") {
            i += 1;
            const start = i;

            while (i < len && source[i] !== "'" && source[i] !== "\n") {
                i += 1;
            }
            if (source[i] !== "'") {
                fail("unterminated literal string");
            }
            const out = source.slice(start, i);

            i += 1;
            return out;
        }

        return fail("expected string");
    };

    const readKeySegment = () => {
        skipWsAndComments(false);
        if (source[i] === '"' || source[i] === "'") {
            return readString();
        }
        const start = i;

        while (i < len && /[A-Za-z0-9_-]/.test(source[i])) {
            i += 1;
        }
        if (i === start) {
            fail("expected key");
        }
        return source.slice(start, i);
    };

    const readDottedKey = () => {
        const parts = [readKeySegment()];

        while (i < len) {
            skipWsAndComments(false);
            if (source[i] !== ".") {
                break;
            }
            i += 1;
            parts.push(readKeySegment());
        }
        return parts;
    };

    const ensureTable = (rootObj, pathParts) => {
        let cur = rootObj;

        for (const part of pathParts) {
            if (!Object.hasOwn(cur, part)) {
                cur[part] = Object.create(null);
            }
            const next = cur[part];

            if (Array.isArray(next)) {
                cur = next[next.length - 1];
            } else if (isTable(next)) {
                cur = next;
            } else {
                fail(`cannot redefine scalar key "${part}" as table`);
            }
        }
        return cur;
    };

    const assignKeyPath = (targetObj, pathParts, value) => {
        const parent = ensureTable(targetObj, pathParts.slice(0, -1));
        const leaf = pathParts[pathParts.length - 1];

        parent[leaf] = value;
    };

    const readValue = () => {
        skipWsAndComments(false);
        const ch = source[i];

        if (ch === '"' || ch === "'") {
            return readString();
        }
        if (ch === "[") {
            i += 1;
            const arr = [];

            for (;;) {
                skipWsAndComments(true);
                if (source[i] === "]") {
                    i += 1;
                    return arr;
                }
                arr.push(readValue());
                skipWsAndComments(true);
                if (source[i] === ",") {
                    i += 1;
                    continue;
                }
                if (source[i] === "]") {
                    i += 1;
                    return arr;
                }
                fail("expected ',' or ']' in array");
            }
        }
        if (ch === "{") {
            i += 1;
            const tbl = Object.create(null);

            for (;;) {
                skipWsAndComments(true);
                if (source[i] === "}") {
                    i += 1;
                    return tbl;
                }
                const key = readDottedKey();

                skipWsAndComments(false);
                if (source[i] !== "=") {
                    fail("expected '=' in inline table");
                }
                i += 1;
                assignKeyPath(tbl, key, readValue());
                skipWsAndComments(true);
                if (source[i] === ",") {
                    i += 1;
                    continue;
                }
                if (source[i] === "}") {
                    i += 1;
                    return tbl;
                }
                fail("expected ',' or '}' in inline table");
            }
        }

        const start = i;

        while (i < len && !/[ \t\r\n,\]}#]/.test(source[i])) {
            i += 1;
        }
        const token = source.slice(start, i);

        if (!token) {
            fail("expected value");
        }
        if (token === "true") {
            return true;
        }
        if (token === "false") {
            return false;
        }
        return token;
    };

    const root = Object.create(null);
    let currentTable = root;

    while (i < len) {
        skipWsAndComments(true);
        if (i >= len) {
            break;
        }
        if (source.startsWith("[[", i)) {
            i += 2;
            const key = readDottedKey();

            skipWsAndComments(false);
            if (!source.startsWith("]]", i)) {
                fail("expected ']]'");
            }
            i += 2;
            const parent = ensureTable(root, key.slice(0, -1));
            const leaf = key[key.length - 1];

            if (!Object.hasOwn(parent, leaf)) {
                parent[leaf] = [];
            }
            if (!Array.isArray(parent[leaf])) {
                fail(`expected array of tables at "${leaf}"`);
            }
            const entry = Object.create(null);

            parent[leaf].push(entry);
            currentTable = entry;
        } else if (source[i] === "[") {
            i += 1;
            const key = readDottedKey();

            skipWsAndComments(false);
            if (source[i] !== "]") {
                fail("expected ']'");
            }
            i += 1;
            currentTable = ensureTable(root, key);
        } else {
            const key = readDottedKey();

            skipWsAndComments(false);
            if (source[i] !== "=") {
                fail("expected '='");
            }
            i += 1;
            assignKeyPath(currentTable, key, readValue());
        }
        skipWsAndComments(false);
        if (i < len && source[i] !== "\n" && source[i] !== "\r") {
            fail("expected end of line");
        }
    }

    return root;
};

const isPathOnlySpec = (spec) =>
    isTable(spec) &&
    typeof spec.path === "string" &&
    spec.git === undefined &&
    spec.registry === undefined &&
    spec["registry-index"] === undefined;

const hasPinnedGitSource = (source) => {
    const body = source.slice("git+".length).split("#")[0];
    const qIndex = body.indexOf("?");

    if (qIndex === -1) {
        return false;
    }
    const params = new URLSearchParams(body.slice(qIndex + 1));

    if (params.has("branch") || params.has("tag")) {
        return false;
    }
    const revs = params.getAll("rev");

    return revs.length === 1 && GIT_REV_RE.test(revs[0]);
};

const checkWorkspaceDeps = (workspaceManifestRel, toml, errors) => {
    const workspaceDeps = toml.workspace?.dependencies;

    if (!isTable(workspaceDeps)) {
        return;
    }

    for (const [depKey, spec] of Object.entries(workspaceDeps)) {
        const crateName = isTable(spec) && typeof spec.package === "string" ? spec.package : depKey;
        const label = crateName === depKey ? `"${depKey}"` : `"${depKey}" (crate "${crateName}")`;

        if (isPathOnlySpec(spec)) {
            continue;
        }
        if (isTable(spec) && typeof spec.git === "string") {
            const validGit =
                typeof spec.rev === "string" &&
                GIT_REV_RE.test(spec.rev) &&
                spec.branch === undefined &&
                spec.tag === undefined;

            if (!validGit) {
                errors.push(
                    `${workspaceManifestRel}: [workspace.dependencies] git dependency ${label} must set a 40-char lowercase hex rev without branch or tag`,
                );
            }
            continue;
        }

        const version = typeof spec === "string" ? spec : isTable(spec) ? spec.version : undefined;

        if (typeof version !== "string" || !EXACT_VERSION_RE.test(version)) {
            errors.push(
                `${workspaceManifestRel}: [workspace.dependencies] registry dependency ${label} must use an exact "=x.y.z" pin, got ${JSON.stringify(version)}`,
            );
        }
    }
};

const checkMemberDepTable = (manifestRel, memberName, sectionName, table, errors) => {
    if (!isTable(table)) {
        return;
    }

    for (const [depKey, spec] of Object.entries(table)) {
        const crateName = isTable(spec) && typeof spec.package === "string" ? spec.package : depKey;
        const label = crateName === depKey ? `"${depKey}"` : `"${depKey}" (crate "${crateName}")`;

        if (isTable(spec) && spec.workspace === true) {
            continue;
        }
        if (isPathOnlySpec(spec)) {
            continue;
        }
        if (isTable(spec) && typeof spec.git === "string") {
            const validGit =
                typeof spec.rev === "string" &&
                GIT_REV_RE.test(spec.rev) &&
                spec.branch === undefined &&
                spec.tag === undefined;

            if (!validGit) {
                errors.push(
                    `${manifestRel} (crate "${memberName}"): git dependency ${label} in [${sectionName}] must set a 40-char lowercase hex rev without branch or tag`,
                );
            }
            continue;
        }

        errors.push(
            `${manifestRel} (crate "${memberName}"): registry dependency ${label} in [${sectionName}] must inherit from [workspace.dependencies] with workspace = true`,
        );
    }
};

const checkMemberToml = (manifestRel, memberName, toml, errors) => {
    for (const section of DEP_TABLES) {
        checkMemberDepTable(manifestRel, memberName, section, toml[section], errors);
    }
    if (isTable(toml.target)) {
        for (const [cfg, targetEntry] of Object.entries(toml.target)) {
            if (!isTable(targetEntry)) {
                continue;
            }
            for (const section of DEP_TABLES) {
                checkMemberDepTable(
                    manifestRel,
                    memberName,
                    `target.${cfg}.${section}`,
                    targetEntry[section],
                    errors,
                );
            }
        }
    }
};

const main = () => {
    const cargo = spawnSync(
        "cargo",
        ["metadata", "--format-version", "1", "--no-deps", "--offline"],
        { cwd: process.cwd(), encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
    );

    if (cargo.error) {
        throw cargo.error;
    }
    if (cargo.status !== 0) {
        console.error(cargo.stderr.trim() || "cargo metadata failed");
        process.exitCode = 1;
        return;
    }

    const metadata = JSON.parse(cargo.stdout);
    const workspaceRoot = metadata.workspace_root;
    const memberIds = new Set(metadata.workspace_members);
    const relManifest = (manifestPath) =>
        relative(workspaceRoot, manifestPath).replaceAll("\\", "/") || "Cargo.toml";
    const errors = [];

    const rootManifestPath = join(workspaceRoot, "Cargo.toml");

    if (existsSync(rootManifestPath)) {
        const rootToml = parseToml(readFileSync(rootManifestPath, "utf8"), "Cargo.toml");

        checkWorkspaceDeps("Cargo.toml", rootToml, errors);
    }

    for (const pkg of metadata.packages) {
        if (!memberIds.has(pkg.id)) {
            continue;
        }
        const manifestRel = relManifest(pkg.manifest_path);
        const memberToml = parseToml(readFileSync(pkg.manifest_path, "utf8"), manifestRel);

        checkMemberToml(manifestRel, pkg.name, memberToml, errors);

        for (const dep of pkg.dependencies) {
            if (dep.source === null && dep.registry === null && typeof dep.path === "string") {
                continue;
            }
            if (
                (typeof dep.source === "string" && dep.source.startsWith("registry+")) ||
                dep.registry !== null
            ) {
                if (!EXACT_VERSION_RE.test(dep.req)) {
                    errors.push(
                        `${manifestRel} (crate "${pkg.name}", workspace Cargo.toml): registry dependency "${dep.name}" must use an exact "=x.y.z" pin, got ${JSON.stringify(dep.req)}`,
                    );
                }
            } else if (typeof dep.source === "string" && dep.source.startsWith("git+")) {
                if (!hasPinnedGitSource(dep.source)) {
                    errors.push(
                        `${manifestRel} (crate "${pkg.name}", workspace Cargo.toml): git dependency "${dep.name}" must be pinned to a 40-char lowercase hex rev, got ${JSON.stringify(dep.source)}`,
                    );
                }
            } else {
                errors.push(
                    `${manifestRel} (crate "${pkg.name}"): dependency "${dep.name}" has unsupported unpinned source ${JSON.stringify(dep.source)}`,
                );
            }
        }
    }

    if (errors.length > 0) {
        console.error("ERROR: unpinned or inline Rust dependencies detected:");
        for (const err of new Set(errors)) {
            console.error(`  - ${err}`);
        }
        process.exitCode = 1;
    }
};

main();
