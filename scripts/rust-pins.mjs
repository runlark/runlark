#!/usr/bin/env node
// Fails when any Rust registry dependency is not declared in [workspace.dependencies] with an
// exact =x.y.z pin and inherited via workspace = true, or when any git dependency lacks a 40-char
// lowercase hex rev. Runs offline with `cargo metadata --format-version 1 --no-deps --offline`.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { isTable, parseToml } from "./toml.mjs";

const EXACT_VERSION_RE = /^=\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;
const GIT_REV_RE = /^[0-9a-f]{40}$/;
const DEP_TABLES = ["dependencies", "dev-dependencies", "build-dependencies"];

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

        if ((isTable(spec) && spec.workspace === true) || isPathOnlySpec(spec)) {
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
    if (!isTable(toml.target)) {
        return;
    }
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
};

const main = () => {
    const cargo = spawnSync(
        "cargo",
        ["metadata", "--format-version", "1", "--no-deps", "--offline"],
        { cwd: process.cwd(), encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
    );

    if (cargo.error) {
        console.error(`cargo metadata failed: ${cargo.error.message}`);
        process.exitCode = 1;
        return;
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
        checkWorkspaceDeps(
            "Cargo.toml",
            parseToml(readFileSync(rootManifestPath, "utf8"), "Cargo.toml"),
            errors,
        );
    }

    for (const pkg of metadata.packages) {
        if (!memberIds.has(pkg.id)) {
            continue;
        }
        const manifestRel = relManifest(pkg.manifest_path);

        checkMemberToml(
            manifestRel,
            pkg.name,
            parseToml(readFileSync(pkg.manifest_path, "utf8"), manifestRel),
            errors,
        );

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
                        `${manifestRel} (crate "${pkg.name}"): registry dependency "${dep.name}" must use an exact "=x.y.z" pin, got ${JSON.stringify(dep.req)}`,
                    );
                }
            } else if (typeof dep.source === "string" && dep.source.startsWith("git+")) {
                if (!hasPinnedGitSource(dep.source)) {
                    errors.push(
                        `${manifestRel} (crate "${pkg.name}"): git dependency "${dep.name}" must be pinned to a 40-char lowercase hex rev, got ${JSON.stringify(dep.source)}`,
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
