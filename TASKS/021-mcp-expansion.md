# TASK-021: MCP 出口补全（7 → 10 工具）

**状态**：进行中（2026-11-29）
**关联**：`TASKS/019-multi-repo.md`（sessions 来源）、P-09（workspace 来源）、
`SPEC.md` US-6、施工图第一批

## 目标

把 core 已有但只在桌面端可用的能力铺到 MCP，并新增一个「评审证据包」工具，
把「编排而非重造」做到极致。零新算法，全部复用 `repo-prism-core`。

| 工具 | 数据来源 | 新契约 |
|------|---------|--------|
| `repoprism_workspace` | `Git::workspace()` | 复用 `contracts/workspace.json` |
| `repoprism_sessions` | `RepoSet::roots()/len()/cap()` | 内联轻量对象，无需 contract |
| `repoprism_review_pack` | snapshot + analyze + impact + commits 编排 | 内联，`max_chars` budget 截断 |

## 关键设计

### review_pack 为什么放在 MCP 层

它是「多个只读工具的编排结果」，不是一个新的 core 数据模型；唯一消费者是 Agent。
放 MCP 层避免污染 core 的模型契约与线格式闸门。若将来 CLI/桌面端也要用，再上移 core。

### budget 截断（防止撑爆 Agent 上下文）

- `max_chars`：默认 12000，上限 40000，下限 1000（clamp）。
- 按优先级保留：状态(snapshot) > 风险(analyze) > 影响面(impact) > 提交历史(commits)。
- 超预算时从低优先级开始丢弃字段，并置 `truncated: true`、`truncated_sections: [...]`。
- 每个 section 保留其完整 JSON（不切半个对象），宁可整个 section 不返回。

### 不读 blob 内容

证据包只给变更文件清单（来自 snapshot.status），不含 blob 内容；要内容由 Agent
按需调 `repoprism_blob`（P-10 先量后读边界不变）。

### sessions 工具的语义

返回**当前进程**已打开的仓库会话（长驻 MCP 进程内），字段：
`{ open: [roots], count, cap }`。零子进程（只读 `RepoSet` 的内存表）。
注意：这是进程私有视图，重启为空——描述里要写明，避免 Agent 误以为是全局状态。

## 改动清单

| 文件 | 内容 |
|------|------|
| `crates/repo-prism-mcp/src/main.rs` | 3 个工具的 schema + call_tool 分支 + truncate 辅助函数 |
| `crates/repo-prism-mcp/tests/protocol.rs` | tools/list 改 10 个；3 个工具各 1+ 测试；截断行为测试 |

## 验收

- [ ] `tools/list` 恰好 10 个工具，全部只读描述
- [ ] 三工具真实子进程协议测试通过
- [ ] review_pack 的 budget 截断有测试（小 budget → truncated=true，且高优先级 section 仍在）
- [ ] `read-only-guard.sh` 通过（无写动词）
- [ ] Windows 交叉 clippy 通过
