#!/usr/bin/env node
// 版本同步器：从 project.config.json 的 version 单一真源回写所有版本声明。
//
// 为什么需要它：版本号在本项目里被多种构建体系各自要求写一份 —— npm 的
// package.json（根包、launcher、4 个平台包）、Cargo 的 Cargo.toml 与 Cargo.lock、
// Tauri 的 tauri.conf.json。它们没法互相 import，所以过去靠人肉同步 11 处，
// 漏一处就出「tag 是 0.6.0、安装包写 0.5.0」的事故（v0.6.0 首次发版翻车）。
//
// 现在流程变成：
//   1. 只改 project.config.json 的 version
//   2. pnpm sync:version   ← 本脚本，回写全部 manifest
//   3. pnpm release:dry    ← check-versions 校验所有文件都对齐了真源
//
// 本脚本是这些字段的**唯一写入者**；不要手工改这些生成字段。
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const config = JSON.parse(readFileSync(join(root, "project.config.json"), "utf8"));
const version = config.version;
const changed = [];

/** 读取相对路径文件。 */
function read(relativePath) {
  return readFileSync(join(root, relativePath), "utf8");
}

/** 仅当内容变化时才写回，避免无谓的 mtime 抖动。 */
function rewrite(relativePath, transform) {
  const before = read(relativePath);
  const after = transform(before);
  if (after !== before) {
    writeFileSync(join(root, relativePath), after);
    if (!changed.includes(relativePath)) changed.push(relativePath);
  }
}

/** 替换 JSON 里第一个 "version": "..." 的值。 */
const setJsonVersion = (source) => source.replace(/("version"\s*:\s*")[^"]+(")/, `$1${version}$2`);

// 1. 根 package.json
rewrite("package.json", setJsonVersion);

// 2. Cargo.toml [workspace.package] version
rewrite("Cargo.toml", (s) =>
  s.replace(/(\[workspace\.package\][\s\S]*?\nversion\s*=\s*")[^"]+(")/, `$1${version}$2`),
);

// 3. tauri.conf.json
rewrite("src-tauri/tauri.conf.json", setJsonVersion);

// 3b. Claude Code 插件清单（G-01）：随主版本走，避免插件停在旧版本
rewrite("repo-prism-plugin/.claude-plugin/plugin.json", setJsonVersion);

// 4. launcher package.json：自身 version + 4 条 optionalDependencies
rewrite("npm/launcher/package.json", (s) => {
  let out = setJsonVersion(s);
  for (const platform of config.platforms) {
    const escaped = platform.npmPackage.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    out = out.replace(new RegExp(`("${escaped}"\\s*:\\s*")[^"]+(")`), `$1${version}$2`);
  }
  return out;
});

// 5–8. 4 个平台包 package.json（目录名 = npmPackage 去掉 scope）
for (const platform of config.platforms) {
  const shortName = platform.npmPackage.split("/")[1];
  rewrite(`npm/platforms/@repoprism/${shortName}/package.json`, setJsonVersion);
}

// 9–12. Cargo.lock 里每个 workspace 成员的版本
// 成员名从 Cargo.toml 的 members 读，逐个取各自 [package].name，避免硬编码清单。
const cargoToml = read("Cargo.toml");
const membersBlock = /\[workspace\][\s\S]*?members\s*=\s*\[([\s\S]*?)\]/.exec(cargoToml);
if (!membersBlock) throw new Error("Cargo.toml 里找不到 [workspace] members");
const members = [...membersBlock[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
for (const member of members) {
  const manifest = read(`${member}/Cargo.toml`);
  const nameMatch = /\[package\]\s*\n\s*name\s*=\s*"([^"]+)"/.exec(manifest);
  if (!nameMatch) continue;
  const escaped = nameMatch[1].replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  rewrite("Cargo.lock", (s) =>
    s.replace(
      new RegExp(`(\\[\\[package\\]\\]\\nname = "${escaped}"\\nversion = ")[^"]+(")`),
      `$1${version}$2`,
    ),
  );
}

console.log(`synced version ${version} -> ${changed.length} file(s)`);
for (const file of changed) console.log(`  ${file}`);
