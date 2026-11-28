# TASK-022: Blame 逐行归属视图

**状态**：✅ 已完成（2026-11-29）
**关联**：施工图第二批、`SPEC.md` US-3、P-10（先量后读边界）

## 目标

给仓库加逐行归属（blame）能力，覆盖 core / CLI / MCP / 桌面端四个出口。

## 关键决策

1. **按需命令，不进快照**：`Git::blame()` 恰好 1 次子进程，与 `snapshot()` 的 2 次门禁隔离。
   测试 `blame_is_exactly_one_subprocess_and_does_not_touch_snapshot_contract` 钉死这一点。
2. **`git blame` 参数是 `rev -- path`**，不是 `rev:path`（那是 `cat-file` 的语法）——
   第一版实现踩了这个坑，`git blame --line-porcelain "HEAD:a.txt"` 报
   `fatal: no such path 'HEAD:a.txt' in HEAD`，已修正。
3. **解析用 `--line-porcelain`**：每行重复完整元数据，解析不必跨块维护状态；
   正文行以 TAB 开头，取 TAB 之后的全部字节（不按行切，兼容行内含任意字节）。
4. **扁平模型不进 P-13 线格式契约框架**：`BlameEntry` 无枚举/可空/union，
   契约机制主要防的是那些；前端 `api.ts` 做字段存在性校验即可。

## 改动清单

| 文件 | 内容 |
|------|------|
| `crates/repo-prism-core/src/model.rs` | `BlameEntry` 模型 |
| `crates/repo-prism-core/src/git.rs` | `parse_blame_porcelain` 纯函数 + `Git::blame()` + 2 单测 |
| `crates/repo-prism-core/tests/blame.rs` | 3 个真实仓库集成测试（含 spawn 契约） |
| `crates/repo-prism-cli/src/main.rs` | `blame` 子命令 |
| `crates/repo-prism-mcp/src/main.rs` | `repoprism_blame`（第 11 个工具） |
| `crates/repo-prism-mcp/tests/protocol.rs` | 工具数 7→11 + blame 工具测试 |
| `src-tauri/src/lib.rs` | `get_blame` 命令 + 注册 |
| `src/lib/api.ts` | `BlameEntry` + `getBlame()` 字段校验 |
| `src/components/BlamePanel.tsx/.css` | 独立按需面板 |
| `src/App.tsx` | 「逐行归属」开关按钮 |

## 验收（全绿）

- `cargo test -p repo-prism-core --test blame`：3 passed
- `cargo test -p repo-prism-core --lib git::tests::parse_blame`：2 passed
- `cargo test -p repo-prism-mcp --test protocol`：27 passed
- `cargo clippy --workspace --all-targets -- -D warnings`：通过
- Windows 交叉 clippy：通过
- `read-only-guard.sh`：通过
- `pnpm typecheck/lint/test(170)/build`：通过
- 命令名门禁 19/19；产物 `?.`/`??` = 0，ES2019 解析 PASS
