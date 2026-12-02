# MCP 客户端联调矩阵

> 补丁 P-15 的产出记录。用户按 `EXPANSION-USER-MANUAL.md` 第二节完成实机联调后填写。
> **进展（2026-11-29）**：Cursor 已实机校验通过；Claude Desktop 仍待测。

## 服务端现状

- 协议：MCP stdio / JSON-RPC 2.0，协议版本 2024-11-05
- 工具数：**12**（inspect / commits / detail / analyze / remote / blob / impact /
  workspace / sessions / review_pack / blame / hotspots）
- 冷启动：`npx -y @repoprism/mcp`，首次拉包后返回 12 个工具
- 测试：`crates/repo-prism-mcp/tests/protocol.rs` 28 项真实子进程测试全绿

## 客户端矩阵

| 客户端 | 版本 | 配置方式 | 工具数显示 | 首次连接 | 真实调用 | 已知差异 |
|--------|------|---------|-----------|---------|---------|---------|
| Claude Desktop | 待测 | claude_desktop_config.json | 待测 | 待测 | 待测 | — |
| Cursor | 用户实机 | ~/.cursor/mcp.json | ✅ 12 | ✅ | ✅ | 无 |

## 待用户填写

1. Claude Desktop 的实际版本（Cursor 已校验通过）；
2. Claude Desktop「工具数显示」是否与服务端 12 一致；
3. Claude Desktop「首次连接」是否成功（无需重启等异常）；
4. Claude Desktop「真实调用」用 `repoprism_inspect <本地仓库路径>` 是否返回结果；
5. 任何差异（工具不显示、路径解析、超时等）。

补充：Claude Code 插件 `claude plugin validate ./repo-prism-plugin` 已由用户实机校验通过（G-01 本地自检部分），上架 marketplace 仍待官方渠道。
