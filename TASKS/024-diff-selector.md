# TASK-024: 跨提交 / 跨分支 Diff 接线

**状态**：✅ 已完成（2026-11-29）
**关联**：施工图第二批、`SPEC.md` US-3

## 目标

把 core 已有的 `Git::diff(from, to)` 与 Tauri `get_diff` 接到桌面端 UI，
让用户能比较两个分支 / 标签 / SHA。这是**接线**，不是新算法。

## 关键决策

1. **零 core 改动**：`Git::diff()` / Tauri `get_diff` / 前端 `getDiff` 全部已存在，
   本卡只加一个面板与入口，diff() 的子进程数不变。
2. **留空语义**：from/to 留空 → 前端传 `null` → 后端按「工作区 vs 索引」处理（既有语义）。
3. **复用渲染**：直接嵌 `DiffView`，不重写并排/统一布局。

## 改动清单

| 文件 | 内容 |
|------|------|
| `src/components/DiffRangePanel.tsx/.css` | from/to 输入 + 比较按钮 + DiffView 结果 |
| `src/App.tsx` | 「比较差异」开关按钮 + 面板渲染 |

## 验收（全绿）

- `pnpm typecheck/lint/test(170)/build`：通过
- 产物 `?.`/`??` = 0，ES2019 解析 PASS（维持 Safari13 兼容）
- note：diff() 无 core 改动，命令名门禁仍 20/20
