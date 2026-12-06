import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const REPO_ROOT = path.resolve(__dirname, "..");

const ts = require(path.join(REPO_ROOT, "apps", "desktop", "node_modules", "typescript"));

const TARGET_DIRS = ["apps", "crates", "tests", "scripts"];
const ROOT_FILES = ["Cargo.toml"];
const SKIP_DIRS = new Set([
  "node_modules",
  "target",
  "dist",
  "build",
  ".git",
  ".tauri",
  "gen",
  "screenshots",
]);

function isIdentChar(ch) {
  return /[A-Za-z0-9_]/.test(ch);
}

function collectCommentRangesRust(text) {
  const ranges = [];
  const n = text.length;
  let i = 0;

  while (i < n) {
    const ch = text[i];

    if (
      (ch === "r" || ((ch === "b" || ch === "c") && text[i + 1] === "r")) &&
      (i === 0 || !isIdentChar(text[i - 1]))
    ) {
      let p = ch === "r" ? i + 1 : i + 2;
      let hashes = 0;
      while (p < n && text[p] === "#") {
        hashes++;
        p++;
      }
      if (p < n && text[p] === '"') {
        p++;
        while (p < n) {
          if (text[p] === '"') {
            let closeHashes = 0;
            let q = p + 1;
            while (closeHashes < hashes && q < n && text[q] === "#") {
              closeHashes++;
              q++;
            }
            if (closeHashes === hashes) {
              p = q;
              break;
            }
          }
          p++;
        }
        i = p;
        continue;
      }
    }

    if (ch === '"' || ((ch === "b" || ch === "c") && text[i + 1] === '"' && (i === 0 || !isIdentChar(text[i - 1])))) {
      i = ch === '"' ? i + 1 : i + 2;
      while (i < n) {
        if (text[i] === "\\") {
          i += 2;
          continue;
        }
        if (text[i] === '"') {
          i++;
          break;
        }
        i++;
      }
      continue;
    }

    if (ch === "'") {
      if (i + 1 < n && text[i + 1] === "\\") {
        i += 3;
        while (i < n && text[i] !== "'" && text[i] !== "\n") {
          if (text[i] === "\\") i++;
          i++;
        }
        if (i < n && text[i] === "'") i++;
        continue;
      }
      if (i + 2 < n && text[i + 2] === "'" && text[i + 1] !== "\n" && text[i + 1] !== "\r") {
        i += 3;
        continue;
      }
      i++;
      continue;
    }

    if (ch === "/" && i + 1 < n && text[i + 1] === "/") {
      const start = i;
      i += 2;
      while (i < n && text[i] !== "\n" && text[i] !== "\r") {
        i++;
      }
      ranges.push({ start, end: i, needsSpace: false });
      continue;
    }

    if (ch === "/" && i + 1 < n && text[i + 1] === "*") {
      const start = i;
      i += 2;
      let depth = 1;
      while (i < n && depth > 0) {
        if (text[i] === "/" && i + 1 < n && text[i + 1] === "*") {
          depth++;
          i += 2;
        } else if (text[i] === "*" && i + 1 < n && text[i + 1] === "/") {
          depth--;
          i += 2;
        } else {
          i++;
        }
      }
      const before = start > 0 ? text[start - 1] : " ";
      const after = i < n ? text[i] : " ";
      ranges.push({
        start,
        end: i,
        needsSpace: isIdentChar(before) && isIdentChar(after),
      });
      continue;
    }

    i++;
  }

  return ranges;
}

function collectCommentRangesTypeScript(text, filePath) {
  const ext = path.extname(filePath).toLowerCase();
  const scriptKind =
    ext === ".tsx"
      ? ts.ScriptKind.TSX
      : ext === ".ts"
        ? ts.ScriptKind.TS
        : ts.ScriptKind.JS;

  const sf = ts.createSourceFile(filePath, text, ts.ScriptTarget.Latest, true, scriptKind);
  const seen = new Map();

  function addRange(start, end, needsSpace = false) {
    const key = `${start}:${end}`;
    if (!seen.has(key)) {
      seen.set(key, { start, end, needsSpace });
    }
  }

  function addTrivia(pos, isTrailing) {
    const list = isTrailing
      ? ts.getTrailingCommentRanges(text, pos)
      : ts.getLeadingCommentRanges(text, pos);
    if (!list) return;
    for (const c of list) {
      const before = c.pos > 0 ? text[c.pos - 1] : " ";
      const after = c.end < text.length ? text[c.end] : " ";
      const needsSpace =
        c.kind === ts.SyntaxKind.MultiLineCommentTrivia &&
        isIdentChar(before) &&
        isIdentChar(after);
      addRange(c.pos, c.end, needsSpace);
    }
  }

  function walk(node) {
    if (node.kind === ts.SyntaxKind.JsxText) {
      return;
    }

    if (ts.isJsxExpression(node) && !node.expression) {
      const start = node.getStart(sf);
      const end = node.getEnd();
      const slice = text.slice(start, end);
      if (slice.includes("/*") || slice.includes("//")) {
        addRange(start, end, false);
        return;
      }
    }

    if (node.kind !== ts.SyntaxKind.SyntaxList) {
      addTrivia(node.pos, false);
      addTrivia(node.end, true);
    }

    for (const child of node.getChildren(sf)) {
      walk(child);
    }
  }

  walk(sf);
  return Array.from(seen.values());
}

function collectCommentRangesCss(text) {
  const ranges = [];
  const n = text.length;
  let i = 0;

  while (i < n) {
    const ch = text[i];
    if (ch === '"' || ch === "'") {
      const q = ch;
      i++;
      while (i < n) {
        if (text[i] === "\\") {
          i += 2;
          continue;
        }
        if (text[i] === q) {
          i++;
          break;
        }
        i++;
      }
      continue;
    }
    if (ch === "/" && i + 1 < n && text[i + 1] === "*") {
      const start = i;
      i += 2;
      while (i < n && !(text[i] === "*" && i + 1 < n && text[i + 1] === "/")) {
        i++;
      }
      if (i + 1 < n) i += 2;
      ranges.push({ start, end: i, needsSpace: false });
      continue;
    }
    i++;
  }

  return ranges;
}

function collectCommentRangesMarkup(text) {
  const ranges = [];
  const n = text.length;
  let i = 0;

  while (i < n) {
    if (text.startsWith("<![CDATA[", i)) {
      const end = text.indexOf("]]>", i + 9);
      i = end === -1 ? n : end + 3;
      continue;
    }
    if (text.startsWith("<!--", i)) {
      const end = text.indexOf("-->", i + 4);
      const close = end === -1 ? n : end + 3;
      ranges.push({ start: i, end: close, needsSpace: false });
      i = close;
      continue;
    }
    if (text[i] === '"' || text[i] === "'") {
      const q = text[i];
      i++;
      while (i < n && text[i] !== q) i++;
      if (i < n) i++;
      continue;
    }
    i++;
  }

  return ranges;
}

function collectCommentRangesHashLang(text, allowTripleStrings) {
  const ranges = [];
  const n = text.length;
  let i = 0;

  while (i < n) {
    const ch = text[i];
    if (allowTripleStrings && (text.startsWith('"""', i) || text.startsWith("'''", i))) {
      const q3 = text.slice(i, i + 3);
      i += 3;
      while (i < n) {
        if (q3 === '"""' && text[i] === "\\") {
          i += 2;
          continue;
        }
        if (text.startsWith(q3, i)) {
          i += 3;
          break;
        }
        i++;
      }
      continue;
    }
    if (ch === '"' || ch === "'") {
      const q = ch;
      i++;
      while (i < n) {
        if (q === '"' && text[i] === "\\") {
          i += 2;
          continue;
        }
        if (text[i] === q) {
          i++;
          break;
        }
        i++;
      }
      continue;
    }
    if (ch === "#") {
      const start = i;
      i++;
      while (i < n && text[i] !== "\n" && text[i] !== "\r") {
        i++;
      }
      ranges.push({ start, end: i, needsSpace: false });
      continue;
    }
    i++;
  }

  return ranges;
}

function collectCommentRangesPowerShell(text) {
  const ranges = [];
  const n = text.length;
  let i = 0;

  while (i < n) {
    const ch = text[i];
    if (ch === '"' || ch === "'") {
      const q = ch;
      i++;
      while (i < n) {
        if (text[i] === "`" && q === '"') {
          i += 2;
          continue;
        }
        if (text[i] === q) {
          if (i + 1 < n && text[i + 1] === q) {
            i += 2;
            continue;
          }
          i++;
          break;
        }
        i++;
      }
      continue;
    }
    if (text.startsWith("<#", i)) {
      const end = text.indexOf("#>", i + 2);
      const close = end === -1 ? n : end + 2;
      ranges.push({ start: i, end: close, needsSpace: false });
      i = close;
      continue;
    }
    if (ch === "#") {
      const start = i;
      i++;
      while (i < n && text[i] !== "\n" && text[i] !== "\r") {
        i++;
      }
      ranges.push({ start, end: i, needsSpace: false });
      continue;
    }
    i++;
  }

  return ranges;
}

function mergeRanges(ranges) {
  if (ranges.length === 0) return [];
  const sorted = [...ranges].sort((a, b) => a.start - b.start || b.end - a.end);
  const merged = [sorted[0]];
  for (let i = 1; i < sorted.length; i++) {
    const prev = merged[merged.length - 1];
    const cur = sorted[i];
    if (cur.start <= prev.end) {
      if (cur.end > prev.end) {
        prev.end = cur.end;
      }
      prev.needsSpace = prev.needsSpace || cur.needsSpace;
    } else {
      merged.push({ ...cur });
    }
  }
  return merged;
}

function applyCommentRemoval(text, rawRanges) {
  const ranges = mergeRanges(rawRanges);
  if (ranges.length === 0) return text;

  const MARK = "\uE000";
  const lineEnding = text.includes("\r\n") ? "\r\n" : "\n";

  let out = "";
  let pos = 0;
  for (const r of ranges) {
    out += text.slice(pos, r.start);
    const commentText = text.slice(r.start, r.end);
    const newlineMatches = commentText.match(/\r\n|\r|\n/g);
    if (newlineMatches) {
      out += MARK;
      for (const nl of newlineMatches) {
        out += nl + MARK;
      }
    } else if (r.needsSpace) {
      out += " ";
    } else {
      out += MARK;
    }
    pos = r.end;
  }
  out += text.slice(pos);

  const outLines = out.split(/\r\n|\r|\n/);
  const cleaned = [];
  let prevWasBlank = false;

  for (const rawLine of outLines) {
    const hadCommentMarker = rawLine.includes(MARK);
    const line = rawLine.split(MARK).join("").replace(/[ \t]+$/, "");
    if (hadCommentMarker && line.trim().length === 0) {
      continue;
    }
    if (line.length === 0) {
      if (cleaned.length === 0 || prevWasBlank) {
        continue;
      }
      prevWasBlank = true;
      cleaned.push("");
    } else {
      prevWasBlank = false;
      cleaned.push(line);
    }
  }

  while (cleaned.length > 0 && cleaned[0] === "") {
    cleaned.shift();
  }

  const hadTrailingNewline = text.endsWith("\n") || text.endsWith("\r");
  let result = cleaned.join(lineEnding);
  if (hadTrailingNewline && result.length > 0 && !result.endsWith(lineEnding)) {
    result += lineEnding;
  }
  return result;
}

function collectFiles(rootDir) {
  const results = [];

  for (const relFile of ROOT_FILES) {
    const full = path.join(rootDir, relFile);
    if (fs.existsSync(full)) results.push(full);
  }

  function walk(dir) {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      if (SKIP_DIRS.has(entry.name)) continue;
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        walk(full);
      } else {
        results.push(full);
      }
    }
  }

  for (const sub of TARGET_DIRS) {
    const fullSub = path.join(rootDir, sub);
    if (fs.existsSync(fullSub)) walk(fullSub);
  }

  return results;
}

function stripFile(filePath, dryRun) {
  const ext = path.extname(filePath).toLowerCase();
  const base = path.basename(filePath);
  const original = fs.readFileSync(filePath, "utf8");

  let ranges = null;
  if (ext === ".rs") {
    ranges = collectCommentRangesRust(original);
  } else if (ext === ".ts" || ext === ".tsx" || ext === ".js" || ext === ".mjs") {
    ranges = collectCommentRangesTypeScript(original, filePath);
  } else if (ext === ".css") {
    ranges = collectCommentRangesCss(original);
  } else if (ext === ".html" || ext === ".xml") {
    ranges = collectCommentRangesMarkup(original);
  } else if (ext === ".toml" || base === ".gitignore") {
    ranges = collectCommentRangesHashLang(original, ext === ".toml");
  } else if (ext === ".ps1") {
    ranges = collectCommentRangesPowerShell(original);
  } else {
    return null;
  }

  const updated = applyCommentRemoval(original, ranges);
  if (updated === original) return null;

  if (!dryRun) {
    fs.writeFileSync(filePath, updated, "utf8");
  }
  return { filePath, removedCount: ranges.length };
}

function main() {
  const dryRun = process.argv.includes("--dry-run");
  const files = collectFiles(REPO_ROOT);
  const changed = [];

  for (const f of files) {
    const res = stripFile(f, dryRun);
    if (res) changed.push(res);
  }

  const totalComments = changed.reduce((sum, item) => sum + item.removedCount, 0);
  console.log(
    JSON.stringify(
      {
        dryRun,
        filesScanned: files.length,
        filesModified: changed.length,
        commentsRemoved: totalComments,
        files: changed.map((c) => ({
          file: path.relative(REPO_ROOT, c.filePath),
          comments: c.removedCount,
        })),
      },
      null,
      2
    )
  );
}

main();
