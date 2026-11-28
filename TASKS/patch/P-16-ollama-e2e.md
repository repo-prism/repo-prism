# 补丁 P-16：真实 Ollama 端到端验证

- **日期**：2026-11-29
- **状态**：⏸ 待用户在本地执行（需安装 Ollama + 模型；沙箱内无法完成）
- **关联**：施工图第四批、`SPEC.md` US-7、P-07 / P-08

## 目标

我们这一侧的 HTTP 路径已被 P-07（回环 stub 真实往返）与 P-08（字段契约逐字取自
官方文档、代理不得改道回环）覆盖。缺的是"某个具体版本的真实 Ollama 响应与假设一致"。
本补丁闭合这最后半步。

## 现状（我们这一侧已完成）

- `tests/summarizer_http.rs` / `summarizer_contract.rs` / `summarizer_egress.rs` 全绿
- 出网边界：只走回环地址、默认关闭、只送相对路径

## 需要用户执行

见 `docs/EXPANSION-USER-MANUAL.md` 第三节「真实 Ollama 验证」。
完成后把结果记入 `SPEC.md` US-7（把 `[待实现]` 改为 `[已实现]` 或如实记录差异）。
