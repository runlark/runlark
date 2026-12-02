#!/usr/bin/env node
// Enforces the Aeneas-extractable Rust subset (ADR 0009, req-ddd-aeneas) on
// crates/runlark-domain/src/kernel/** before Lean extraction runs in CI (#133).
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const KERNEL_GLOBS = [
    "crates/runlark-domain/src/kernel/*.rs",
    "crates/runlark-domain/src/kernel/**/*.rs",
];
const ALLOWED_DERIVES = new Set(["Debug", "Clone", "Copy", "PartialEq", "Eq"]);
const ALLOWED_USE_ROOTS = new Set(["core", "alloc", "std", "self", "super"]);

// Replace comments and string/character literals with spaces while preserving line numbers.
const stripCommentsAndStrings = (source) => {
    let out = "";
    let i = 0;

    while (i < source.length) {
        const ch = source[i];
        const next = source[i + 1];

        // Line comment
        if (ch === "/" && next === "/") {
            while (i < source.length && source[i] !== "\n") {
                out += " ";
                i += 1;
            }
            continue;
        }

        // Nested block comment
        if (ch === "/" && next === "*") {
            let depth = 1;
            out += "  ";
            i += 2;
            while (i < source.length && depth > 0) {
                if (source[i] === "/" && source[i + 1] === "*") {
                    depth += 1;
                    out += "  ";
                    i += 2;
                } else if (source[i] === "*" && source[i + 1] === "/") {
                    depth -= 1;
                    out += "  ";
                    i += 2;
                } else {
                    out += source[i] === "\n" ? "\n" : " ";
                    i += 1;
                }
            }
            continue;
        }

        // Raw string literal r#"..."# or br#"..."#
        let rawPrefix = 0;
        if (ch === "r" && (next === '"' || next === "#")) {
            rawPrefix = 1;
        } else if (ch === "b" && next === "r" && (source[i + 2] === '"' || source[i + 2] === "#")) {
            rawPrefix = 2;
        }
        if (rawPrefix > 0) {
            let hashes = 0;
            let cursor = i + rawPrefix;
            while (source[cursor] === "#") {
                hashes += 1;
                cursor += 1;
            }
            if (source[cursor] === '"') {
                const closing = `"${"#".repeat(hashes)}`;
                out += " ".repeat(cursor - i + 1);
                i = cursor + 1;
                while (i < source.length && !source.startsWith(closing, i)) {
                    out += source[i] === "\n" ? "\n" : " ";
                    i += 1;
                }
                if (source.startsWith(closing, i)) {
                    out += " ".repeat(closing.length);
                    i += closing.length;
                }
                continue;
            }
        }

        // Normal or byte string literal
        if (ch === '"' || (ch === "b" && next === '"')) {
            const step = ch === "b" ? 2 : 1;
            out += " ".repeat(step);
            i += step;
            while (i < source.length) {
                if (source[i] === "\\") {
                    out += "  ";
                    i += 2;
                    continue;
                }
                if (source[i] === '"') {
                    out += " ";
                    i += 1;
                    break;
                }
                out += source[i] === "\n" ? "\n" : " ";
                i += 1;
            }
            continue;
        }

        // Character literal (not a lifetime like 'a)
        if (ch === "'") {
            const charMatch = /^'(?:\\.|[^'\\\r\n])'/.exec(source.slice(i));
            if (charMatch) {
                out += " ".repeat(charMatch[0].length);
                i += charMatch[0].length;
                continue;
            }
        }

        out += ch;
        i += 1;
    }

    return out;
};

const lineOf = (source, index) => {
    let line = 1;
    for (let i = 0; i < index; i += 1) {
        if (source[i] === "\n") {
            line += 1;
        }
    }
    return line;
};

const FORBIDDEN_PATTERNS = [
    { pattern: /\basync\b/g, reason: "`async` is forbidden in the pure synchronous Aeneas kernel" },
    { pattern: /\bdyn\b/g, reason: "`dyn` trait objects are forbidden in the Aeneas kernel" },
    { pattern: /\bunsafe\b/g, reason: "`unsafe` is forbidden in the Aeneas kernel" },
    {
        pattern: /\bwhile\b/g,
        reason: "`while` loops are forbidden; iterate over slices or ranges with `for`",
    },
    {
        pattern: /\bloop\b/g,
        reason: "`loop` is forbidden; iterate over bounded slices or ranges with `for`",
    },
    {
        pattern: /\b(?:Cell|RefCell|UnsafeCell|OnceCell|OnceLock|LazyLock|Mutex|RwLock)\b/g,
        reason: "interior mutability is forbidden in the Aeneas kernel",
    },
    {
        pattern:
            /\b(?:AtomicBool|AtomicIsize|AtomicUsize|AtomicI8|AtomicU8|AtomicI16|AtomicU16|AtomicI32|AtomicU32|AtomicI64|AtomicU64|AtomicPtr)\b|\bsync::atomic\b/g,
        reason: "atomics are forbidden in the Aeneas kernel",
    },
    {
        pattern: /\b(?:Rc|Arc|Weak)\b/g,
        reason: "shared ownership (`Rc`, `Arc`, `Weak`) is forbidden in the Aeneas kernel",
    },
    {
        pattern: /\b(?:Fn|FnMut|FnOnce)\b/g,
        reason: "closure traits/objects are forbidden in kernel data and signatures",
    },
    {
        pattern:
            /\b(?:std|core)::(?:fs|net|io|process|env|time|thread)\b|\b(?:SystemTime|Instant)\b/g,
        reason: "I/O, environment, threads and wall-clock APIs are forbidden in the pure kernel",
    },
    {
        pattern: /\bextern\s+crate\s+(?!(?:core|alloc|std)\b)[A-Za-z0-9_]+/g,
        reason: "external crates are forbidden in the Aeneas kernel",
    },
];

const checkDerives = (file, stripped, violations) => {
    const deriveRegex = /#\s*\[\s*derive\s*\(([^)]*)\)\s*\]/g;
    let match;
    while ((match = deriveRegex.exec(stripped)) !== null) {
        const traits = match[1]
            .split(",")
            .map((item) => item.trim())
            .filter(Boolean);
        for (const trait of traits) {
            const shortName = trait.split("::").pop();
            if (
                !ALLOWED_DERIVES.has(shortName) ||
                (trait.includes("::") && !/^(?:core|std)::/.test(trait))
            ) {
                violations.push({
                    file,
                    line: lineOf(stripped, match.index),
                    reason: `#[derive(${trait})] is forbidden; only Debug, Clone, Copy, PartialEq and Eq are allowed`,
                });
            }
        }
    }
};

const checkImportsAndPaths = (file, stripped, violations) => {
    const useRegex = /\buse\s+(?:::)?([A-Za-z0-9_]+)(?:::([A-Za-z0-9_]+))?/g;
    let match;
    while ((match = useRegex.exec(stripped)) !== null) {
        const root = match[1];
        const second = match[2];
        if (root === "crate") {
            if (second !== "kernel") {
                violations.push({
                    file,
                    line: lineOf(stripped, match.index),
                    reason: `\`use crate::${second ?? ""}\` is forbidden; kernel code may only import within \`crate::kernel\``,
                });
            }
            continue;
        }
        if (!ALLOWED_USE_ROOTS.has(root)) {
            violations.push({
                file,
                line: lineOf(stripped, match.index),
                reason: `\`use ${root}\` is forbidden; kernel code may only use core, alloc and std`,
            });
        }
    }

    const qualifiedCrate =
        /\b(?:serde|serde_json|thiserror|tokio|rusqlite|reqwest|uuid|sha2|hex)::/g;
    while ((match = qualifiedCrate.exec(stripped)) !== null) {
        violations.push({
            file,
            line: lineOf(stripped, match.index),
            reason: `external crate path \`${match[0]}\` is forbidden in the Aeneas kernel`,
        });
    }
};

const checkStoredFnPointers = (file, stripped, violations) => {
    // Inside struct or enum bodies `{ ... }` or tuple structs `struct Foo( ... );`, forbid `fn(...)`.
    const adtRegex =
        /\b(?:struct|enum)\s+[A-Za-z0-9_]+(?:\s*<[^>]*>)?\s*(?:\{([^}]*)\}|\(([^;]*)\)\s*;)/g;
    let match;
    while ((match = adtRegex.exec(stripped)) !== null) {
        const body = match[1] ?? match[2] ?? "";
        const fnPtr = /\bfn\s*\(/.exec(body);
        if (fnPtr) {
            const bodyOffset = match.index + match[0].indexOf(body) + fnPtr.index;
            violations.push({
                file,
                line: lineOf(stripped, bodyOffset),
                reason: "function pointers stored in data types are forbidden in the Aeneas kernel",
            });
        }
    }
};

const main = () => {
    const top = execFileSync("git", ["rev-parse", "--show-toplevel"], { encoding: "utf8" }).trim();
    const files = execFileSync("git", ["ls-files", "-z", "--", ...KERNEL_GLOBS], {
        cwd: top,
        encoding: "utf8",
    })
        .split("\0")
        .filter((file) => Boolean(file) && existsSync(join(top, file)));

    if (files.length === 0) {
        console.error("ERROR: no kernel Rust files found under crates/runlark-domain/src/kernel/");
        process.exitCode = 1;
        return;
    }

    const violations = [];

    for (const file of files) {
        const raw = readFileSync(join(top, file), "utf8");
        const stripped = stripCommentsAndStrings(raw);

        for (const { pattern, reason } of FORBIDDEN_PATTERNS) {
            pattern.lastIndex = 0;
            let match;
            while ((match = pattern.exec(stripped)) !== null) {
                violations.push({ file, line: lineOf(stripped, match.index), reason });
            }
        }

        checkDerives(file, stripped, violations);
        checkImportsAndPaths(file, stripped, violations);
        checkStoredFnPointers(file, stripped, violations);
    }

    if (violations.length > 0) {
        for (const v of violations) {
            console.error(`${v.file}:${v.line}: ${v.reason}`);
        }
        process.exitCode = 1;
    }
};

main();
