#!/usr/bin/env node
// 发布一致性校验 —— 以 project.config.json 为唯一真源。
//
// 过去这个脚本只检查「八处版本号互相一致」—— 但如果有人把八处一起改错，
// 它照样放行。现在改为**对齐真源**：所有版本声明必须等于 project.config.json
// 的 version，并且 workflow / launcher 里的关键参数（平台矩阵、Node/pnpm 版本、
// 工具数、macOS 最低版本）也必须与该真源一致。
//
// 这套参数过去散在 release.yml（两处 matrix）、npm-publish.yml、launcher.js、
// ci.yml 里，加一个平台或升一次 Node 要改 N 处、漏一处就到发版才炸。现在：
//   - 真源：project.config.json
//   - 生成：scripts/sync-version.mjs（版本）
//   - 校验：本脚本，被 ci.yml 的 release:dry 与 release.yml 的 verify 调用
//
// 关键：这里对 workflow 的校验是**保守的字符串核对**——只校验「期望值确实出现
// 在对应文件里」，不做脆弱的 YAML AST 解析。这样 workflow 结构怎么调整都不误报，
// 真正防的是「真源改了、某个 workflow 忘了跟」这类漂移。
//
// 用法：
//   node scripts/check-versions.mjs                      # 对齐真源 + 参数核对
//   node scripts/check-versions.mjs --expect 0.6.0       # 还要求真源等于指定版本
//   node scripts/check-versions.mjs --expect-ref v0.6.0  # 用 tag 校验（自动去 v）

import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

/** @param {string} relativePath */
function read(relativePath) {
  const full = join(root, relativePath);
  if (!existsSync(full)) {
    throw new Error(`缺少文件：${relativePath}`);
  }
  return readFileSync(full, "utf8");
}

/** 读 TOML 里某个段（`[section]`）下 `key = "value"` 的值，读不到返回 null。 */
function sectionValue(text, section, key) {
  let inside = false;
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (line.startsWith("[")) {
      inside = line === section;
      continue;
    }
    if (!inside) continue;
    const match = new RegExp(`^${key}\\s*=\\s*"([^"]+)"`).exec(line);
    if (match) return match[1];
  }
  return null;
}

/** 根 Cargo.toml 的 `[workspace] members` 列出的成员目录。 */
function workspaceMembers() {
  const match = /\[workspace\][\s\S]*?members\s*=\s*\[([\s\S]*?)\]/.exec(read("Cargo.toml"));
  if (!match) {
    throw new Error("Cargo.toml 里找不到 [workspace] members");
  }
  return [...match[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}

/** 成员在 `[package]` 段声明的包名。 */
function packageName(member) {
  return sectionValue(read(`${member}/Cargo.toml`), "[package]", "name");
}

/** 成员必须是继承版本，不能硬编码。 */
function checkInheritance() {
  const problems = [];
  for (const member of workspaceMembers()) {
    const manifest = `${member}/Cargo.toml`;
    if (/^version\s*=/m.test(read(manifest))) {
      problems.push(`${manifest} 硬编码了 version，应改成 version.workspace = true`);
    }
  }
  return problems;
}

/** Cargo.lock 里每个成员的版本必须与真源一致。 */
function checkLockfile(version) {
  const problems = [];
  const lock = read("Cargo.lock");
  for (const member of workspaceMembers()) {
    const name = packageName(member);
    if (!name) {
      problems.push(`${member}/Cargo.toml 的 [package] 段里没有 name`);
      continue;
    }
    const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const match = new RegExp(
      `\\[\\[package\\]\\]\\nname = "${escaped}"\\nversion = "([^"]+)"`,
    ).exec(lock);
    if (!match) {
      problems.push(`Cargo.lock 里找不到 workspace 成员 ${name}`);
    } else if (match[1] !== version) {
      problems.push(
        `Cargo.lock 里 ${name} 是 ${match[1]}，与真源 ${version} 不一致 —— ` +
          "跑 pnpm sync:version 后重新提交",
      );
    }
  }
  return problems;
}

/**
 * 校验 workflow / launcher 里的关键参数与真源一致。
 * 每个规则：{ 文件, 说明, 至少包含这些子串 }。子串来自 project.config.json。
 */
function checkConfigDrift(config) {
  const problems = [];
  const rule = (file, label, needles) => {
    let text;
    try {
      text = read(file);
    } catch {
      problems.push(`核对 ${label} 时读不到 ${file}`);
      return;
    }
    for (const needle of needles) {
      if (!text.includes(needle)) {
        problems.push(
          `${file} 里找不到 "${needle}"（${label}，真源在 project.config.json；` +
            "若是有意改动请同步更新 workflow/launcher 与真源）",
        );
      }
    }
  };

  const node = String(config.toolchain.node);
  const pnpm = String(config.toolchain.pnpm);
  const tools = String(config.mcp.toolCount);
  const minMacOS = String(config.mcp.minMacOSX64);

  // Node 版本：三个 workflow 的 setup-node
  rule(".github/workflows/ci.yml", "Node 版本", [`node-version: ${node}`]);
  rule(".github/workflows/release.yml", "Node 版本", [`node-version: ${node}`]);
  rule(".github/workflows/npm-publish.yml", "Node 版本", [`node-version: ${node}`]);

  // pnpm 版本：两个用到 pnpm 的 workflow
  rule(".github/workflows/ci.yml", "pnpm 版本", [`version: ${pnpm}`]);
  rule(".github/workflows/release.yml", "pnpm 版本", [`version: ${pnpm}`]);

  // 工具数：CI 的 stdio 冒烟断言
  rule(".github/workflows/ci.yml", "MCP 工具数", [
    `tools.length!==${tools}`,
    `expected ${tools} tools`,
  ]);

  // 平台矩阵：launcher 的 4 个 key + release.yml 的 4 个 MCP 平台
  for (const platform of config.platforms) {
    rule("npm/launcher/launcher.js", `平台 ${platform.key}`, [`"${platform.key}"`]);
    rule("npm/launcher/package.json", `平台包 ${platform.npmPackage}`, [
      `"${platform.npmPackage}"`,
    ]);
    rule(".github/workflows/release.yml", `MCP 平台 ${platform.key}`, [
      `npm: ${platform.key}`,
    ]);
    // release.yml 里 CLI/MCP 均用 rustTarget，检查 target 出现
    rule(".github/workflows/release.yml", `编译目标 ${platform.rustTarget}`, [
      platform.rustTarget,
    ]);
  }

  // macOS 最低版本：release.yml 三处（cli + mcp + desktop）、tauri 配置、校验脚本
  rule(".github/workflows/release.yml", "macOS Intel 部署目标", [
    `min_env: ${minMacOS}`,
  ]);
  // desktop job 用 args 交叉编译 Intel 桌面包，target 取自真源，同样锁 10.15。
  const desktopIntel = config.platforms.find((p) => p.key === "darwin-x64");
  if (desktopIntel) {
    rule(".github/workflows/release.yml", "桌面包 Intel target", [
      `args: --target ${desktopIntel.rustTarget}`,
    ]);
  }
  rule("src-tauri/tauri.conf.json", "桌面包最低系统版本", [
    `"minimumSystemVersion": "${minMacOS}"`,
  ]);
  rule("scripts/check-macos-minos.sh", "macOS 最低版本默认值", [minMacOS]);

  // 桌面前端语法目标：必须锁在 10.15 的 WKWebView(Safari 13)能解析的级别。
  // Vite 8 默认是 safari16.4，产物会残留 ?. / ?? 导致 10.15 上黑屏，这条规则防止回退。
  if (config.desktop?.viteBuildTarget) {
    const viteTarget = String(config.desktop.viteBuildTarget);
    rule("vite.config.ts", "桌面前端 build.target", [
      `target: "${viteTarget}"`,
    ]);
  }

  return problems;
}

function parseArgs(argv) {
  const options = { expect: null };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--expect") {
      options.expect = argv[i + 1] ?? null;
      i += 1;
    } else if (arg === "--expect-ref") {
      const ref = argv[i + 1] ?? "";
      options.expect = ref.replace(/^refs\/tags\//, "").replace(/^v/, "");
      i += 1;
    } else if (arg.startsWith("--expect=")) {
      options.expect = arg.slice("--expect=".length);
    } else {
      throw new Error(`无法识别的参数：${arg}`);
    }
  }
  return options;
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  const config = JSON.parse(read("project.config.json"));
  const truth = config.version;

  // 所有版本声明必须等于真源
  const sources = [
    { path: "project.config.json", version: truth },
    { path: "package.json", version: JSON.parse(read("package.json")).version },
    {
      path: "Cargo.toml [workspace.package]",
      version: sectionValue(read("Cargo.toml"), "[workspace.package]", "version"),
    },
    {
      path: "src-tauri/tauri.conf.json",
      version: JSON.parse(read("src-tauri/tauri.conf.json")).version,
    },
    {
      path: "npm/launcher/package.json",
      version: JSON.parse(read("npm/launcher/package.json")).version,
    },
    {
      // Claude Code 插件清单（G-01）：插件随主版本一起走，不能停在旧版本。
      path: "repo-prism-plugin/.claude-plugin/plugin.json",
      version: JSON.parse(read("repo-prism-plugin/.claude-plugin/plugin.json")).version,
    },
  ];
  for (const platform of config.platforms) {
    const shortName = platform.npmPackage.split("/")[1];
    const path = `npm/platforms/@repoprism/${shortName}/package.json`;
    sources.push({ path, version: JSON.parse(read(path)).version });
  }
  // launcher 的 optionalDependencies 也必须对齐
  const launcherDeps = JSON.parse(read("npm/launcher/package.json")).optionalDependencies;
  for (const platform of config.platforms) {
    sources.push({
      path: `npm/launcher optionalDependencies[${platform.npmPackage}]`,
      version: launcherDeps[platform.npmPackage],
    });
  }

  const failures = [];
  const unreadable = sources.filter((source) => !source.version);
  if (unreadable.length > 0) {
    failures.push(`读不到版本号：${unreadable.map((s) => s.path).join("、")}`);
  } else {
    for (const source of sources) {
      if (source.version !== truth) {
        failures.push(
          `${source.path} 是 ${source.version}，与真源 ${truth} 不一致 —— 跑 pnpm sync:version`,
        );
      }
    }
  }

  if (options.expect && truth !== options.expect) {
    failures.push(`真源版本 ${truth} 与期望的 ${options.expect} 不一致`);
  }

  failures.push(...checkInheritance());
  failures.push(...checkLockfile(truth));
  failures.push(...checkConfigDrift(config));

  if (failures.length > 0) {
    console.error("发布一致性校验失败：");
    for (const line of failures) {
      console.error(`  - ${line}`);
    }
    process.exit(1);
  }

  console.log(`ok: version ${truth} aligned across ${sources.length} declarations`);
  console.log(
    `ok: config drift clear (node ${config.toolchain.node}, pnpm ${config.toolchain.pnpm}, ` +
      `${config.platforms.length} platforms, ${config.mcp.toolCount} tools, macOS ${config.mcp.minMacOSX64}+` +
      (config.desktop?.viteBuildTarget ? `, vite target ${config.desktop.viteBuildTarget}` : "") + ")",
  );
}

main();
