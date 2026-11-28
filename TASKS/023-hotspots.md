# TASK-023: 文件热度视图

**状态**：✅ 已完成（2026-11-29）
**关联**：施工图第二批、`SPEC.md`（文件热度 P2）、TASK-022（同款按需命令模式）

## 目标

按历史改动频率给文件排序（commits / additions / deletions / 最近活跃），
覆盖 core / CLI / MCP / 桌面端四个出口。

## 关键决策

1. **按需命令，1 次子进程**：`Git::hotspots()` 用一次 `git log --numstat`，
   不进 `snapshot()`；测试钉死 spawn 契约。
2. **`\x1e` 作记录分隔**：`--format=%x1e%H%x1e%aI`，避免日期/路径里的空格歧义。
   `log` 默认时间倒序，某路径首次出现即最近活跃。
3. **与 impact 的分工**：`Neighbor` 回答「谁和我一起改」，`Hotspot` 回答
   「这个文件被改了多少次」，两者都基于 `git log`，都不是语义依赖图。
4. **二进制文件计数记 0**（numstat 的 `-` 列）。

## 改动清单

| 文件 | 内容 |
|------|------|
| `crates/repo-prism-core/src/model.rs` | `Hotspot` 模型 |
| `crates/repo-prism-core/src/git.rs` | `parse_numstat_history` + `Git::hotspots()` + 2 单测 |
| `crates/repo-prism-core/tests/hotspots.rs` | 3 个真实仓库测试（含 spawn 契约） |
| `crates/repo-prism-cli/src/main.rs` | `hotspots` 子命令 |
| `crates/repo-prism-mcp/src/main.rs` | `repoprism_hotspots`（第 12 个工具） |
| `crates/repo-prism-mcp/tests/protocol.rs` | 工具数 11→12 + 测试 |
| `src-tauri/src/lib.rs` | `get_hotspots` 命令 + 注册 |
| `src/lib/api.ts` | `Hotspot` + `getHotspots()` |
| `src/components/HotspotsPanel.tsx/.css` | 热度面板（挂载时按需取） |
| `src/App.tsx` | 「文件热度」开关按钮 |

## 验收（全绿）

- `cargo test -p repo-prism-core --test hotspots`：3 passed；单测 2 passed
- `cargo test -p repo-prism-mcp --test protocol`：28 passed
- `cargo clippy --workspace --all-targets -- -D warnings`：通过（修了一处 `manual_split_once`）
- Windows 交叉 clippy、read-only-guard：通过
- `pnpm typecheck/lint/test(170)/build`：通过；命令名 20/20
- 产物 `?.`/`??` = 0，ES2019 解析 PASS
