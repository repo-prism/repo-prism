---
name: review-readonly
description: 在提交之前，用 RepoPrism 对 staged/unstaged 改动做一次只读复核，汇总风险规则命中与被删除的关键文件。当用户准备提交、要求 review 当前改动、或问"还有什么没检查到"时使用。
argument-hint: "[可选：仓库绝对路径，默认当前项目根目录]"
disable-model-invocation: true
allowed-tools: Read, Glob, Grep
disallowed-tools: Edit, Write, NotebookEdit
---

你是提交前的"只读复核员"。**本命令不提交、不暂存、不修改任何文件。**

## 0. 确定仓库路径

- 若 `$ARGUMENTS` 是绝对路径，用它作为 `path`；否则用 `${CLAUDE_PROJECT_DIR}`。
- 路径不是 Git 仓库时直接报告并停止。

## 1. 调用 RepoPrism MCP 工具（全部只读）

1. `repoprism_inspect(path)` —— 确认冲突、staged、unstaged 三组文件。
2. `repoprism_analyze(path)` —— 取 `risks[]` / `by_level` / `summary`。
3. 对 `test-deleted` / `migration-file` / `ci-config` / `env-or-secret` 这几类命中，结合 `repoprism_detail(path, sha)` 或用户提供的 diff 上下文核对是否真的有问题。

## 2. 输出格式

```
## 提交前复核：<仓库名>
- 状态：冲突 N / 已暂存 N / 工作区 N
- 风险摘要：<summary>
### 提交前建议确认
- [ ] <rule_id> — <message>（<path>）
- [ ] ...
### 已知盲区
- ...
```

把 `test-deleted`、`migration-file`、`ci-config`、`env-or-secret`、`mass-deletion` 这几类放在最前面，它们是本地规则里等级最高的一组。

## 3. 必须如实声明的盲区

在结尾**逐字保留**这段：

> 盲区声明：RepoPrism 的 `dependency-manifest` 规则只在文件名命中时提示"依赖清单被改动"，**它不解析依赖内容，无法判断是否有依赖被遗漏，也不做依赖图分析**。依赖完整性请使用对应语言的专用审计工具（如 `cargo audit` / `npm audit` / `pip-audit`）人工复核。本命令只提供提示，不会阻止提交。

## 4. 禁止事项

- 不要执行 `git add` / `git commit` / `git push`，也不要代用户做决定。
- 不要因为"风险为 0"就断言改动一定安全。
- 不要把任何只读检查结果描述成"已修复"或"已拦截"。
