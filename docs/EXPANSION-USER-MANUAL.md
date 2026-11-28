# 扩展落地 · 用户操作手册

> 本手册只收录**需要你本人账号 / 证书 / 本机环境**才能完成的步骤。
> 所有代码层改动（TASK-021~024、P-14、G-01 的清单对齐）已由我完成并通过验证。
> 标注 ⏸ 的项我无法在沙箱内代办，需你按下面步骤执行。

---

## 目录

1. [快查：哪些已完成、哪些需要你](#0-快查)
2. [签名（暂缓，等证书）](#1-签名)
3. [MCP 客户端联调（P-15）](#2-mcp-客户端联调)
4. [真实 Ollama 验证（P-16）](#3-真实-ollama-验证)
5. [Claude Code 插件上架（G-01）](#4-claude-code-插件上架)
6. [MCP 目录收录（G-02）](#5-mcp-目录收录)
7. [VS Code 扩展 / 目录站（G-03/G-04）](#6-vs-code-扩展--目录站)

---

## 0. 快查

| 项 | 谁做 | 状态 |
|----|------|------|
| TASK-021/022/023/024（代码 + 测试） | 已完成 | ✅ |
| P-14 接线测试、plugin 版本对齐、真源 14 处/12 工具 | 已完成 | ✅ |
| 代码签名 + 公证 | ⏸ 你（需 Apple / Windows 证书） | 暂缓 |
| P-15 客户端联调 | ⏸ 你（需 Claude Desktop / Cursor） | 待执行 |
| P-16 Ollama 验证 | ⏸ 你（需装 Ollama + 模型） | 待执行 |
| G-01 插件上架 marketplace | ⏸ 你（需 Anthropic 账号） | 待执行 |
| G-02 MCP 目录收录 | ⏸ 你（需 GitHub 账号提交 PR） | 待执行 |

---

## 1. 签名

**暂缓**（按你的指示）。完整方案已写在 [`SIGNING.md`](SIGNING.md)，要点：

- **macOS**：Developer ID Application 证书（$99/年 Apple Developer）+ 公证（App Store Connect API 密钥），6 个 GitHub Secrets，钥匙串导入 + hardened runtime。
- **Windows**：OV 证书 + Azure Key Vault（推荐）或 pfx。
- 等你备好证书，把所需项填进 Secrets 后告诉我，我把 workflow 与 `tauri.conf.json` 的改动直接落地。

---

## 2. MCP 客户端联调

目的：把 12 个只读工具在真实客户端里连一次，填 `docs/integration-matrix.md`。

### 2.1 前置

- 本机已安装 Node 22（`node -v`）；
- `npx -y @repoprism/mcp` 能启动（已验证，冷启动返回 12 个工具）。

### 2.2 Claude Desktop

1. 打开配置文件：
   - macOS：`~/Library/Application Support/Claude/claude_desktop_config.json`
   - Windows：`%APPDATA%\Claude\claude_desktop_config.json`
2. 加入：
   ```json
   {
     "mcpServers": {
       "repoprism": {
         "command": "npx",
         "args": ["-y", "@repoprism/mcp"]
       }
     }
   }
   ```
3. 完全退出 Claude Desktop 再重启（必须完全退出，托盘图标也要关）。
4. 新会话里问：「列出 repoprism 提供的工具」——应看到 12 个。
5. 试一次真实调用：「用 repoprism_inspect 查看 <某个本地仓库路径>」。

### 2.3 Cursor

1. Settings → MCP → Add New Global MCP Server，填入同样的 `command` / `args`。
2. 或在 `~/.cursor/mcp.json` 写入同样的 `mcpServers` 配置。
3. 重启 Cursor，在聊天里确认工具列表出现 12 个。

### 2.4 记录结果

在 `docs/integration-matrix.md` 建表：

| 客户端 | 版本 | 工具数 | 首次连接 | 真实调用 | 已知差异 |
|--------|------|--------|---------|---------|---------|
| Claude Desktop | | | ✅/❌ | ✅/❌ | |
| Cursor | | | ✅/❌ | ✅/❌ | |

把遇到的差异（如工具不显示、路径解析差异）如实填入，便于日后排查。

---

## 3. 真实 Ollama 验证

目的：闭合 US-7 最后一个验证缺口（我们的 HTTP 路径已被回环 stub 覆盖，缺真实模型响应）。

### 3.1 安装

```bash
# macOS
brew install ollama
# 或官网 https://ollama.com/download

# 启动服务
ollama serve        # 另开一个终端，保持运行
ollama pull llama3.2:1b   # 拉一个小模型（1B 够用）
```

### 3.2 验证

```bash
# 1. 确认服务活着
curl http://127.0.0.1:11434/api/tags

# 2. 在一个 Git 仓库里跑 AI 摘要（先确保有未提交改动）
cd /path/to/a/repo
repoprism inspect . --json        # 先用 CLI 确认仓库可读
repoprism analyze . --ai          # 触发本地模型摘要（若 CLI 此版本未接 --ai，用桌面端）
```

桌面端路径：打开仓库 → AI 设置 → 启用本地 AI → 填模型名 `llama3.2:1b` →
保存 → 回到变更面板点「AI 摘要」。

### 3.3 断言

- 摘要正常返回（不是报错、不是空）；
- 请求只发往回环地址（`127.0.0.1`），不含仓库绝对路径（我们这侧已有测试证明，这里做端到端确认）；
- 把结果记入 `SPEC.md` US-7：把 `[待实现] 真实模型调用的端到端验证` 改为 `[已实现]`，
  或如实记录"某版本 Ollama 响应与文档不一致"。

---

## 4. Claude Code 插件上架

前置：plugin.json 版本已由我对齐到 0.6.0（并纳入版本真源，14 处一致）。

### 4.1 本地自检

```bash
# 在装了 Claude Code 的机器上
claude plugin validate ./repo-prism-plugin
# 会话内验证两个 skill
/repo-prism:check-blast-radius
/repo-prism:review-readonly
```

### 4.2 上架（需 Anthropic 官方渠道）

Claude Code 插件目前通过官方 marketplace 提交流程（见 Anthropic 文档），
或先以 GitHub 仓库分发：用户添加你的仓库为 plugin source。

```bash
# 用户侧添加（示例，具体命令以 claude CLI 当前版本为准）
claude plugin marketplace add repo-prism/repo-prism
claude plugin install repo-prism
```

把确切命令与能否上架的结果回填到 `docs/distribution.md` 第 1 节。

---

## 5. MCP 目录收录

前置：`npx -y @repoprism/mcp` 已发布且冷启动正常。

### 5.1 提交 PR（以 awesome-mcp-servers 为例）

1. Fork 目标目录仓库；
2. 按格式加一条：名称 RepoPrism、一句话卖点、安装命令 `npx -y @repoprism/mcp`、仓库链接；
3. 提交 PR，等待维护者合并。

`docs/distribution.md` 已列好几个目录站与各自的提交要求，按其中清单逐条做。
Smithery.ai 已核查并放弃（见该文档第 3 节），不必重复。

---

## 6. VS Code 扩展 / 目录站

- **VS Code 扩展（G-03）**：新战线，建议先评估 ROI 再投入。要做的话是独立项目，
  可复用 core 的 JSON 输出。
- **目录站投放（G-04）**：沿用既有 growth-plan 物料（`repo-prism-growth-plan-evaluation.md`
  与 `docs/landing-runbook.md` 第二部分步骤 6），无需新增文档。

---

## 收尾

你完成 2/3/4/5 后，把结果告诉我，我会：
- 更新 `docs/integration-matrix.md`、`SPEC.md` US-7、各任务卡状态；
- 跑一次全量验证，确认真源与门禁仍全绿；
- 若需要，统一打一个新版本（plugin 版本已纳入真源，会自动同步）。
