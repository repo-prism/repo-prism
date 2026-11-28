#!/usr/bin/env node
// RepoPrism MCP launcher.
// 只做一件事：找到当前平台的二进制并把 stdio 原样透传。
// 不联网、不下载、不写缓存目录 —— 与 "100% local" 叙事一致。
const { spawnSync } = require("node:child_process");
const { existsSync } = require("node:fs");
const path = require("node:path");

const key = process.platform + "-" + process.arch;
const PLATFORMS = {
  "linux-x64": ["@repoprism/mcp-linux-x64", "repoprism-mcp"],
  "darwin-x64": ["@repoprism/mcp-darwin-x64", "repoprism-mcp"],
  "darwin-arm64": ["@repoprism/mcp-darwin-arm64", "repoprism-mcp"],
  "win32-x64": ["@repoprism/mcp-win32-x64", "repoprism-mcp.exe"],
};
const hit = PLATFORMS[key];
if (!hit) {
  console.error("Unsupported platform: " + key);
  console.error("Supported: linux-x64, darwin-x64, darwin-arm64, win32-x64");
  process.exit(1);
}
const [pkg, binName] = hit;
let root;
try {
  root = path.dirname(require.resolve(pkg + "/package.json"));
} catch {
  console.error("Missing platform package " + pkg + ".");
  console.error("Reinstall with: npx -y @repoprism/mcp");
  process.exit(1);
}
const bin = path.join(root, "bin", binName);
if (!existsSync(bin)) {
  console.error("Binary missing: " + bin);
  console.error("Reinstall with: npx -y @repoprism/mcp");
  process.exit(1);
}
const r = spawnSync(bin, [], { stdio: "inherit" });
if (r.error) {
  console.error("Failed to start RepoPrism MCP binary: " + r.error.message);
  process.exit(1);
}
process.exit(r.status == null ? 1 : r.status);
