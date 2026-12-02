# 扩展增长卡（G-01 ~ G-04）

> 归 `docs/` 管理，**不占 `TASKS/` 血统号**（产品能力/工程补丁各有序列，增长物料是第三类）。
> 代码层已由 AI 完成；需用户本人账号/环境的步骤见 [`EXPANSION-USER-MANUAL.md`](EXPANSION-USER-MANUAL.md)。

| 卡 | 主题 | 代码层 | 用户层 | 状态 |
|----|------|--------|--------|------|
| G-01 | Claude Code 插件上架 | plugin.json 0.5.0→0.6.0 并纳入版本真源（14 处一致，含反证） | 本地 validate ✅ 已通过；上架操作手册 [`PLUGIN-PUBLISH-MANUAL.md`](PLUGIN-PUBLISH-MANUAL.md) 已备好，待用户执行 | ⏸ 待用户（上架） |
| G-02 | MCP 目录收录 | `npx -y @repoprism/mcp` 冷启动 12 工具已验证 | 向各目录站提交 PR | ⏸ 待用户 |
| G-03 | VS Code 扩展 | 评估中，无代码改动 | 需先定 ROI | 评估 |
| G-04 | 目录站投放 | 沿用既有 growth-plan 物料 | 按 landing-runbook 步骤 6 | ⏸ 待用户 |

## G-01 代码层已完成的具体项

- `repo-prism-plugin/.claude-plugin/plugin.json` version → 0.7.0
- `scripts/check-versions.mjs`：plugin.json 纳入版本声明列表（13→14 处），反证有效
- `scripts/sync-version.mjs`：加 plugin.json 写入点，下次 `sync:version` 自动同步

## 验收

- `node scripts/check-versions.mjs`：14 declarations + 12 tools 全绿
- 反证：手改 plugin.json 版本 → 校验失败（已实测）
