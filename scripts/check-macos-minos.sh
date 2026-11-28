#!/usr/bin/env bash
# 校验 Mach-O 二进制的 LC_BUILD_VERSION minos（最低系统版本）不高于给定上限。
# 用法: check-macos-minos.sh <binary> <max-version>
#   e.g. check-macos-minos.sh target/x86_64-apple-darwin/release/repoprism-mcp 10.15
#
# 依赖 macOS 自带的 vtool（Xcode command line tools，macos-latest runner 上有）。
# 退出码: 0 = minos <= 上限；1 = 超限 / 无法解析 / 缺少 vtool。
set -euo pipefail

bin="${1:?usage: check-macos-minos.sh <binary> <max-version>}"
max="${2:?usage: check-macos-minos.sh <binary> <max-version>}"

if ! command -v vtool >/dev/null 2>&1; then
  echo "::error::vtool 不可用（需 macOS + Xcode command line tools），无法校验 minos"
  exit 1
fi

out="$(vtool -show-build "$bin" 2>&1)" || {
  echo "::error::vtool -show-build 失败：$out"
  exit 1
}

minos="$(printf '%s\n' "$out" | awk '/minos/ {print $2; exit}')"
if [ -z "$minos" ]; then
  echo "::error::未能从 vtool 输出解析 minos："
  printf '%s\n' "$out"
  exit 1
fi

# 用 sort -V 做版本号比较，取 minos 与上限中较小者；若较小者不是 minos 则超限。
lowest="$(printf '%s\n%s\n' "$minos" "$max" | sort -V | head -n1)"
if [ "$lowest" != "$minos" ]; then
  echo "::error::二进制最低系统版本 ${minos} 高于允许上限 ${max}"
  printf '%s\n' "$out"
  exit 1
fi

echo "minos=${minos} <= max=${max}  ✓ ($(basename "$bin"))"
