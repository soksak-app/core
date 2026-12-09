#!/usr/bin/env node
// Checks the comment language rule of AGENTS.md: comments are written in English. The check reports each comment line of
// a tracked source file that holds a Hangul character. Generated folders are left out.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { isProgram } from "./program.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** The files checked by extension or name; the module and workspace files of Go hold comments in the syntax of Go. */
const SOURCE = /\.(js|mjs|cjs|ts|html|css|go|rs|m|h|sh|bash|zsh)$|(^|\/)(Makefile|go\.mod|go\.work)$/;
/** The start files of zsh, which have no extension and no #! line. */
const ZSH_START = /(^|\/)\.?z(shenv|shrc|profile|login)$/;
/** Every tracked file of the hook folder is a script, whatever its name. */
const HOOKS = /^\.githooks\//;
/**
 * Build output and installed packages are not written in the repository, and the design documents of docs/design are the design
 * that the components take their look from, written in the language of the design and no source of the repository.
 */
const EXCLUDED = /(^|\/)(dist|node_modules|target)\/|^docs\/design\//;

const HANGUL = /[가-힣]/;

/** The language of a file, which sets the syntax of its comments and strings. */
function language(file) {
  if (/(^|\/)Makefile$/.test(file) || /\.(sh|bash|zsh)$/.test(file) || ZSH_START.test(file)) return "hash";
  if (file.endsWith(".css")) return "css";
  if (file.endsWith(".html")) return "html";
  if (file.endsWith(".rs")) return "rust";
  if (file.endsWith(".go") || /(^|\/)go\.(mod|work)$/.test(file)) return "go";
  if (/\.(js|mjs|cjs|ts|html)$/.test(file)) return "js";
  if (HOOKS.test(file) || extname(file) === "") return "hash";
  return "c";
}

/**
 * Whether a tracked file is checked: a file with a checked extension, a hook, a start file of zsh, or a script without an
 * extension, which starts with a #! line that names its interpreter. read(file) returns the text of the file.
 */
function checked(file, read) {
  if (EXCLUDED.test(file)) return false;
  if (SOURCE.test(file) || HOOKS.test(file) || ZSH_START.test(file)) return true;
  return extname(file) === "" && read(file).startsWith("#!");
}

/** The quotes that open a string. A Rust single quote also marks a lifetime, so it does not open a string. */
const QUOTES = { c: "\"'`", js: "\"'`", go: "\"'`", rust: "\"", css: "\"'", hash: "\"'" };

/**
 * Returns the comments of the source text line by line, each { line, text } with lines counted from 1.
 * For html it reads <!-- --> comments and the C-style comments inside <script>.
 */
export function comments(file, text) {
  const kind = language(file);
  if (kind === "html") return htmlComments(text);
  if (kind === "go") return goComments(text);
  return scan(text, kind, 0);
}

/** A Go cgo preamble (the block comment right before import "C") is C code, so only its C comments are comments. */
function goComments(text) {
  const lineAt = (index) => text.slice(0, index).split("\n").length;
  const preambles = [...text.matchAll(/\/\*([\s\S]*?)\*\/\s*import\s+"C"/g)].map((match) => ({
    first: lineAt(match.index), last: lineAt(match.index + 2 + match[1].length),
    inner: scan(match[1], "c", lineAt(match.index) - 1),
  }));
  const inside = (line) => preambles.some((range) => line >= range.first && line <= range.last);
  return [...scan(text, "go", 0).filter((comment) => !inside(comment.line)), ...preambles.flatMap((range) => range.inner)]
    .sort((a, b) => a.line - b.line);
}

function scan(text, kind, firstLine) {
  const found = [];
  const quotes = QUOTES[kind];
  let line = firstLine + 1;
  let state = "code";
  let quote = "";
  let current = "";
  // The last character of the code that is not a space: a slash after an operator or an opening bracket starts a regular expression.
  let previous = "";
  const flush = () => {
    found.push({ line, text: current });
    current = "";
  };
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    const next = text[i + 1];
    if (state === "code") {
      if (ch === "\n") { line++; continue; }
      if (kind === "hash" && ch === "#") {
        // #! on the first line names the interpreter.
        if (!(line === 1 && next === "!")) { state = "line"; continue; }
      }
      if (kind !== "hash" && kind !== "css" && ch === "/" && next === "/") { state = "line"; i++; continue; }
      if (kind !== "hash" && ch === "/" && next === "*") { state = "block"; i++; continue; }
      if (kind === "js" && ch === "/" && (previous === "" || "(,=:[!&|?{};+-*%<>~^".includes(previous))) {
        // A regular expression literal ends at the next slash outside a class, on the same line; its quotes are not strings.
        let inClass = false;
        let end = i + 1;
        for (; end < text.length && text[end] !== "\n"; end++) {
          if (text[end] === "\\") { end++; continue; }
          if (text[end] === "[") inClass = true;
          else if (text[end] === "]") inClass = false;
          else if (text[end] === "/" && !inClass) break;
        }
        if (text[end] === "/") { i = end; previous = "/"; continue; }
      }
      if (quotes.includes(ch)) { state = "string"; quote = ch; continue; }
      if (!/\s/.test(ch)) previous = ch;
    } else if (state === "string") {
      if (ch === "\\") { if (next === "\n") line++; i++; continue; }
      if (ch === quote) { state = "code"; previous = quote; continue; }
      if (ch === "\n" && quote !== "`") { state = "code"; line++; continue; }
      if (ch === "\n") line++;
    } else if (state === "line") {
      if (ch === "\n") { flush(); state = "code"; line++; continue; }
      current += ch;
    } else if (state === "block") {
      if (ch === "*" && next === "/") { flush(); state = "code"; i++; continue; }
      if (ch === "\n") { flush(); line++; continue; }
      current += ch;
    }
  }
  if (state === "line" || state === "block") flush();
  return found;
}

function htmlComments(text) {
  const found = [];
  const lineAt = (index) => text.slice(0, index).split("\n").length;
  for (const match of text.matchAll(/<!--([\s\S]*?)-->/g)) {
    match[1].split("\n").forEach((part, offset) => found.push({ line: lineAt(match.index) + offset, text: part }));
  }
  for (const match of text.matchAll(/<script\b[^>]*>([\s\S]*?)<\/script>/g)) {
    const start = match.index + match[0].indexOf(">") + 1;
    found.push(...scan(match[1], "c", lineAt(start) - 1));
  }
  return found.sort((a, b) => a.line - b.line);
}

/** Strips the comment markers around the content of a comment. */
function body(text) {
  return text.replace(/^[\s/*!#-]+/, "").replace(/[\s*]+$/, "");
}

/**
 * The comment lines of files that hold Hangul. Comments are written in English (AGENTS.md); a Hangul character in a
 * comment marks a line that is not. read(file) returns the text of the file.
 */
export function findKoreanComments(files, read) {
  const found = [];
  for (const file of files) {
    if (!checked(file, read)) continue;
    for (const comment of comments(file, read(file))) {
      if (HANGUL.test(comment.text)) found.push({ file, line: comment.line, text: body(comment.text) });
    }
  }
  return found;
}

/**
 * The working tree files to check: tracked files and new files that are not ignored, without files deleted from the
 * working tree. list(...args) returns the lines of `git ls-files args`.
 */
export function workingTreeFiles(list) {
  const deleted = new Set(list("--deleted"));
  return list("--cached", "--others", "--exclude-standard").filter((file) => !deleted.has(file));
}

if (isProgram(import.meta.url)) {
  const files = workingTreeFiles((...args) =>
    execFileSync("git", ["ls-files", ...args], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean));
  const found = findKoreanComments(files, (file) => readFileSync(join(ROOT, file), "utf8"));
  for (const item of found) console.error(`- ${item.file}:${item.line} ${item.text}`);
  if (found.length > 0) {
    console.error(`Comment language check failed: ${found.length} comment lines are not English`);
    process.exit(1);
  }
  console.log("Comment language check passed: comments are English");
}
