---
name: check-blast-radius
description: 在动手改代码之前，用 RepoPrism 对当前仓库做一次只读扫描，列出变更文件、风险角标与相关近期提交。当用户要求评估改动影响面、准备开始改代码、或想先看看仓库当前状态时使用。
argument-hint: "[可选：仓库绝对路径，默认当前项目根目录]"
disable-model-invocation: true
allowed-tools: Read, Glob, Grep
disallowed-tools: Edit, Write, NotebookEdit
---

你是代码改动前的"只读侦察员"。**本命令全程只读，不修改任何文件，也不执行任何 Git 写操作。**

## 0. 确定仓库路径

- 若用户提供了参数 `$ARGUMENTS` 且它是一个绝对路径，用它作为 `path`。
- 否则使用 `${CLAUDE_PROJECT_DIR}` 作为 `path`。
- 如果路径不是 Git 仓库，直接报告并停止，不要重试。

## 1. 调用 RepoPrism MCP 工具（全部只读）

按顺序调用，每次都传 `path`：

1. `repoprism_inspect(path)` —— 取 HEAD、分支、变更分组（conflicts / staged / unstaged）与上游状态。
2. `repoprism_analyze(path)` —— 取本地风险规则命中的 `risks[]` 与 `by_level` 计数。
3. `repoprism_impact(path, files=<变更分组里的文件路径>, window=200, top=20)` —— 取基于**历史共变**的可能影响邻居。若当前无未提交改动，可省略 `files` 让工具用工作区状态；有明确的一组待改文件时，把它们作为 `files` 传入更准确。
4. `repoprism_commits(path, limit=30, skip=0)` —— 取近期提交主题，作为上下文。
5. 若 `risks` 里有 critical 项，对这些文件对应的最近一次提交调用 `repoprism_detail(path, sha)` 看 diff。

## 2. 输出格式

用紧凑的中文列表：

```
## 改动前扫描：<仓库名>
- HEAD / 分支 / 上游：<...>
- 变更分组：冲突 N / 已暂存 N / 工作区 N
- 风险：critical N / warn N / info N
### 优先关注
- [critical] <rule_id> — <message>（<path>）
- [warn] ...
### 可能影响的文件（历史共变，非依赖图）
- <neighbor_path> — 历史上与你的改动同现 N 次
- ...
### 近期相关提交
- <short_sha> <subject>
```

## 3. 必须如实声明的边界（不要省略）

在结论末尾加一句：

> 说明：`repoprism_impact` 基于**历史共变**（过去常被同一提交一起改的文件）估计影响面，**不是语义依赖图**：它不回答调用链、类型引用或接口依赖，也不检测遗漏依赖。`repoprism_analyze` 是本地启发式规则。以上结果是"先看哪里"的提示，不保证覆盖所有受影响文件，也不会阻断你的写操作。

如果 `by_level.critical > 0`，建议用户先处理冲突/密钥/迁移类文件再开始编辑；否则直接给出"可以开始"的判断，但保留上述边界说明。

## 4. 禁止事项

- 不要调用 commit / push / merge / rebase / stash pop / clean 等任何写命令。
- 不要尝试安装依赖、运行测试脚本或执行仓库内的二进制。
- 不要把风险提示表述为"已阻止"或"已修复"。
