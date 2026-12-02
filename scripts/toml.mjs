// Minimal zero-dependency TOML table/scalar parser for Cargo manifests (uses null-prototype maps).

export const isTable = (value) =>
    typeof value === "object" && value !== null && !Array.isArray(value);

export const parseToml = (source, fileLabel) => {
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
                out += source[i] === "\\" ? readBasicEscape(true) : source[i++];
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
                out += source[i++];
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
                out += source[i] === "\\" ? readBasicEscape(false) : source[i++];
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

        parent[pathParts[pathParts.length - 1]] = value;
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
                } else if (source[i] !== "]") {
                    fail("expected ',' or ']' in array");
                }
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
                } else if (source[i] !== "}") {
                    fail("expected ',' or '}' in inline table");
                }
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
        return token === "true" ? true : token === "false" ? false : token;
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
