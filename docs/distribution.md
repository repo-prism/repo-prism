# 分发渠道物料与现状

> 供 W8 渠道提交使用。原则：先证明"装得上、能力真"，再谈"被看见"。
> 零成本是硬约束——任何付费要求都走替代路径。

## 统一一句话卖点

原文 `A 100% local, read-only MCP tool to prevent AI from breaking your repo.`
的问题：`prevent` 是因果夸大——工具只读，只能提示风险，不能阻断 Agent 写操作。

**统一替换（各渠道一致）：**

> A 100% local, read-only MCP tool that surfaces change risks before an AI agent touches your repo.

备选短标题：> Local, read-only Git risk signals for coding agents — no uploads, no writes.

## 1. awesome-mcp-servers（PR）

- 目标仓库：`patchy631/awesome-mcp-servers`（提交前确认贡献规则与目标 repo）。
- 分类：`💻 Developer Tools`（或 `Version Control`）；Rust 用 🦀、本地服务用 🏠，按分类内字母序插入。
- 条目行（一行、客观、无营销词）：

```markdown
- [repo-prism/repo-prism](https://github.com/repo-prism/repo-prism) 🦀 🏠 - Read-only local Git intelligence for coding agents: change risk signals and commit context via MCP.
```

PR 描述必须写三件事：
1. 自述 "I maintain this project."（自我提交要披露）
2. 安装命令 `npx -y @repoprism/mcp`（前提：npm 包已发布）
3. 能力边界一句："Rule-based local heuristics and Git-history co-change, not a dependency graph analyzer."

不要写 `prevent` / `best` / `the only` / `blazing-fast`。

## 2. MCP Market

- 提交页 `https://mcpmarket.com/submit`，填入 GitHub 仓库 URL。
- 免费队列 **$0，平均 4–6 周**；加速 $29（24h + 徽章）与零成本目标冲突，不采用。
- 简介用统一卖点句。提交前 README 必须有可复制安装命令。

## 3. Smithery.ai —— 已核查，放弃

现状（2026-10-31 起）：连接管理服务关停（`run.tools` / `server.smithery.ai`、API、
Connect、Toolbox、账号与 API Key、CLI 与 SDK 全部停止）；`smithery.ai` 仅保留为公共
目录（Arcade.dev 支持），原 `/publish` 页面返回 **404**，无新条目登记入口。

**结论：本渠道放弃**，不按旧 `smithery.yaml` 教程投入时间（G0 决策，时间盒已结案）。

## 提交前共同检查清单

- [x] README 顶部有可复制的 `npx` 安装命令，包名 `@repoprism/mcp` 已核查可注册
- [x] 仓库根目录有 MIT LICENSE（本批补齐）
- [x] README / SPEC / package.json / Cargo.toml / 8 处版本统一为 0.5.0
- [x] 一句话卖点与实际能力一致，不含 `prevent` 类因果夸大
- [x] 有 15 秒以内的 `npx` + `tools/list` 演示素材（见 `docs/demo-script.md`）
- [ ] npm 包已实际发布（依赖 NPM_TOKEN，见落地操作手册）
- [ ] awesome PR 已开、MCP Market 已提交免费队列
