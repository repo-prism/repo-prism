# 补丁 P-14：新增 API 接线的自动化测试

- **日期**：2026-11-29
- **状态**：✅ 完成
- **关联**：施工图第四批、TASK-021/022/023/024

## 目标

项目当前最大盲区是 `App ↔ invoke` 一层只有人工 `pnpm tauri dev` 验证。
本补丁把**可自动化的那一半**（API 入口的参数转发与字段校验）纳入回归线。

## 决策：不引入 jsdom / testing-library

项目刻意收窄依赖（ADR/002 第四节），为一个组件测试引入整套 DOM 环境不划算。
因此本补丁的范围是：`src/lib/api.test.ts` 里用假 `invoke` 钉住本轮新增的
`getBlame` / `getHotspots` / `getDiff` 三个入口——

- 参数转发正确（path/rev/file/limit、空 from/to → null）
- 字段校验有效（缺字段 / 非数组被拒，而不是静默渲染空白）

React 组件内的真实点击（点提交→出 Diff、点按钮→开面板）仍属人工验证，
这一边界如实记录在案，不伪装成"已全自动"。

## 产出

- `src/lib/api.test.ts`：新增 `describe("按需命令入口的接线")` 5 个用例（175 total）
- 配合既有的 `check-invoke-names` 门禁（20/20），前后端命令名漂移当场红
