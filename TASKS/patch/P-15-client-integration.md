# 补丁 P-15：MCP 真实客户端联调

- **日期**：2026-11-29
- **状态**：⏸ 待用户在本地执行（需真实客户端环境；沙箱内无法完成）
- **关联**：施工图第四批、`SPEC.md` US-6、`crates/repo-prism-mcp/tests/protocol.rs`

## 目标

14+ 个子进程协议测试覆盖了协议边界，但从未在 Claude Desktop / Cursor 里实机连过。
本补丁输出一份 `docs/integration-matrix.md`，记录至少两个客户端的配置片段、连接结果、
已知差异。

## 现状（我们这一侧已完成）

- MCP Server 通过 stdio 提供 JSON-RPC 2.0，`npx -y @repoprism/mcp` 冷启动已验证
- 12 个只读工具（含本轮新增的 workspace/sessions/review_pack/blame/hotspots）
- 28 个协议测试全绿（真实子进程）

## 需要用户执行

见 `docs/EXPANSION-USER-MANUAL.md` 第二节「MCP 客户端联调」。
完成后把结果填进 `docs/integration-matrix.md`（模板见手册）。
