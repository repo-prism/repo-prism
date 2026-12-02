# RepoPrism 仓库棱镜

> 100% local, read-only repo intelligence for humans and agents.
> 一个 100% 本地、只读的仓库智能工具，在 AI Agent 动你的代码之前，把变更风险摆到它面前。

```bash
npx -y @repoprism/mcp
```

一个命令启动 MCP Server，无需克隆、无需编译、无需 API Key，也不会把代码发送到任何地方。

## 系统要求

| 平台 | 最低版本 | 说明 |
|---|---|---|
| **macOS (Intel / x64)** | **10.15 Catalina** | Intel 桌面安装包（`_x64.dmg`）、CLI、MCP 二进制均锁定部署目标 10.15 |
| **macOS (Apple Silicon / arm64)** | **11.0 Big Sur** | Apple Silicon 原生下限即 11.0，无 10.15 版本 |
| Windows (x64) | Windows 10 | |
| Linux (x64) | glibc 2.17+ | |
| 系统 Git | 2.13+ | 桌面端与 CLI/MCP 都调用系统 `git`；低于 2.13 会显示兼容模式警告 |

**运行时依赖**：`npx` 入口需要 **Node.js 18 / 20**（macOS 10.15 上可安装的最高版本为 Node 20；Node 22+ 要求 macOS 11.0+，无法用于 10.15）。
若只需独立二进制（`repoprism-mcp`），则**不需要 Node**——它是纯 Rust 静态链接程序，无 C 库依赖（TLS 已关闭、git 走系统命令），
因此 Intel 二进制可在 macOS 10.15+ 直接运行。发布 CI 用 `vtool` 校验 Mach-O 的 `LC_BUILD_VERSION minos ≤ 10.15`。

桌面安装包（Tauri 2）提供 **Intel（`repoprism-app_*_x64.dmg`）** 与 **Apple Silicon（`_aarch64.dmg`）** 两个版本；
Intel 包的最低系统版本由 `tauri.conf.json` 的 `minimumSystemVersion` 设为 10.15，前端 bundle 也已降级到
Safari 13 可解析的语法（`vite.config.ts` 的 `build.target: "safari13"`）——两者缺一都会在 10.15 上黑屏。
当前未做代码签名与公证，安装时会有系统警告。

### 桌面 App 怎么打开仓库

- 点顶栏的 **选择文件夹…**，或把仓库文件夹**拖进窗口**（拖动仓库里的单个文件也可以，会自动退回它所在目录）；也可以直接粘贴本地路径后按回车。
- **最近打开**会出现在欢迎页，点一下就能重开；支持单条移除与清空。历史只存在本机浏览器的 localStorage，不写入仓库，也不上传。
- 快捷键：`Cmd/Ctrl + O` 选择文件夹，`F5` 刷新当前仓库。
- 粘贴远程地址（`https://…`、`git@…`）不会被当成路径：界面会提示先 clone 到本地。打不开时先读标题里的原因，技术原文在「技术细节」里折叠保存；Git 版本等环境信息在右上角 ⚙ →「环境诊断」。

> macOS 10.15 自带 Git 2.21，满足要求。即便遇到更老的 Git（不认识 `--path-format=absolute`），
> 仓库解析也会自动走兼容路径，不会因为选项不兼容而报「not a git repository」。

## 三分钟接入

MCP 工具都要求传 `path`（仓库绝对路径）。下面配置只负责拉起进程，路径由 Agent 用当前项目根目录自动填入。

### Claude Desktop

配置文件路径：macOS `~/Library/Application Support/Claude/claude_desktop_config.json`；Windows `%APPDATA%\Claude\claude_desktop_config.json`。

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

### Cursor

`Settings → MCP → Add Server`，或直接写入 `~/.cursor/mcp.json`：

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

### Claude Code

项目根目录 `.mcp.json`，或 `claude mcp add repoprism -- npx -y @repoprism/mcp`：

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

> Windows 用户：`args` 是字符串数组，不要写额外转义引号；若系统没有 npx，请先安装 Node.js 18+。

重启客户端后，`tools/list` 返回 12 个只读工具：`repoprism_inspect` / `repoprism_commits` / `repoprism_detail` / `repoprism_analyze` / `repoprism_remote` / `repoprism_blob` / `repoprism_impact` / `repoprism_workspace` / `repoprism_sessions` / `repoprism_review_pack` / `repoprism_blame` / `repoprism_hotspots`。

## 能力边界（诚实声明）

- ✅ **只读**：不 commit、不 push、不 merge，不修改被观察仓库的 `.git`，不执行仓库内脚本或 hook。
- ✅ `repoprism_analyze` 是**本地启发式规则**（按文件名、变更类型、行数命中），纯本地、不联网、不调模型。
- ✅ `repoprism_impact` 基于**历史共变**（过去常被同一提交一起改的文件）给出可能影响邻居，100% 本地只读；它**不是语义依赖图**，不回答调用链/类型引用/接口依赖。
- ❌ 不做依赖图/调用图分析，**不能**判定"是否遗漏依赖"。
- ⚠️ 它把风险**提示**给 Agent，不会**阻断** Agent 的写操作；是否采纳由 Agent 与人决定。

## 是什么

RepoPrism 把同一份代码仓库，折射成多种视图：

- 🌳 **提交图**：分支、标签、HEAD、父子关系（虚拟滚动，300 条提交下渲染行数 < 80）✅
- 🧭 **仓库状态**：进行中的操作（合并 / 变基进度 / 摘取 / 回退 / 二分）、worktree / stash 列表 ✅
- 🗂️ **多仓库工作区**：同时打开多个仓库，切换条切换与关闭（上限 8 个，最久未用淘汰） ✅
- 📝 **变更分组**：冲突 / 已暂存 / 工作区 ✅
- ⚠️ **风险标记**：10 条纯本地启发式规则 + 摘要条 ✅
- 🔍 **Diff**：统一 / 并排视图，含 Git 原始行号 ✅
- 🔗 **一键跳转**：GitDiagram / GitIngest / DeepWiki / GitHub.dev ✅
- 🤖 **Agent 协同**：CLI ✅ / Skill ✅ / MCP Server（12 个只读工具）✅
- 🧠 **本地 AI 摘要**：Ollama，仅回环地址，默认关闭 ✅
- 🖼️ **blob 只读预览**：图片对比与预览（PNG / JPEG / GIF / WebP / BMP / SVG，
  修改看「旧 vs 新」并排）、字节预览（前 512 字节十六进制转储）、按版本看文本 ✅
- 📄 **文本化仓库（就地导出）** —— 计划中，当前走 GitIngest 跳转
- 🏗️ **架构图（就地生成）** —— 计划中，当前走 GitDiagram 跳转
- 📚 **AI 文档（就地问答）** —— 计划中，当前走 DeepWiki 跳转

功能状态以 [`SPEC.md`](SPEC.md) 为唯一事实来源；上表未标 ✅ 的能力**尚未实现**。

「本地 AI 摘要」指：默认关闭；启用后 RepoPrism 只会把**文件的相对路径与规则结果**
发给你自己机器上的模型服务（只接受 `http://localhost` / `http://127.0.0.1` / `http://[::1]`），
不发送仓库路径、remote 或 diff 正文，也不会发往任何云端服务。

「blob 只读预览」指：**先看大小、再决定读不读**（超过 4 MiB 一个字节都不读），
只用 `git cat-file`（实测不触发 smudge filter、不触发 hook、不联网，绝不写
`--textconv` / `--filters`），LFS 指针**只识别不下载**，SVG 只经 `<img>` 渲染，
且**不在 diff 里自动预览** —— 必须点击才读。

「音视频播放」是**桌面端独占**能力（TASK-025 / ADR-004）：点「播放」后先把 blob
流式写到系统临时目录（上限 50 MiB，超限只报大小、一个字节都不读），再由 webview
通过临时授权的 `asset://` 地址播放；切换仓库或退出时自动清理，仓库不会被修改。
CLI 与 MCP 不提供这条命令。
桌面端之外，CLI 的 `repoprism blob` 与 MCP 的 `repoprism_blob` 走的是同一套契约，
`--size-only` / `size_only` 只报大小、一个字节都不读。

三处出口（桌面端 / CLI / MCP）拿到的是**同一份 JSON**，它的形状由
`contracts/blob-preview.json` 单边持有：Rust 侧生成它，TypeScript 侧对着它校验。
改任一侧而不同步另一侧，CI 会红。

「多仓库工作区」指：同时打开的仓库**各有一个会话**，切回去不重新读。
上限 8 个，超了淘汰最久未用的那个 —— 淘汰只丢缓存、不丢正确性。
**打开的会话列表不持久化**，重启后是空的（不把访问过的路径写进应用配置）；
但桌面端会在本机浏览器 localStorage 里记一份**最近打开**的历史，方便一键重开 —— 历史只影响界面，不影响会话表或只读语义。

## 不是什么

- ❌ 不是 Git 客户端（不做写操作）
- ❌ 不是代码编辑器
- ❌ 不是 CI/CD 平台
- ❌ 不是代码托管

## 核心原则

1. **只读**：零写操作，不修改被观察仓库
2. **本地优先**：默认不上传代码
3. **AI 协同**：为 Agent 提供结构化数据
4. **编排而非重造**：集成优秀工具，不重复实现

## 快速开始

```bash
# CLI：只读快照（所有 --json 输出共用同一 schema 信封）
repoprism inspect . --json
repoprism commits . --limit 50 --json
repoprism detail . --sha <sha> --json

# 文件内容预览（先量大小再读；--size-only 只读大小、一个字节都不读）
repoprism blob . --file src/main.rs --json
repoprism blob . --file assets/logo.png --size-only --json

# Agent：取出打包好的 Skill
repoprism skill --path      # 打印展开目录
repoprism skill --print     # 直接打印内容

# 桌面应用（开发模式）
pnpm tauri dev
```

MCP Server 见 [`crates/repo-prism-mcp/README.md`](crates/repo-prism-mcp/README.md)，
Agent 使用说明见 [`skill/SKILL.md`](skill/SKILL.md)。

MCP 暴露 12 个只读工具：

| 工具 | 说明 |
|------|------|
| `repoprism_inspect(path)` | 仓库快照（HEAD / 分支 / 标签 / 变更分组） |
| `repoprism_commits(path, limit, skip)` | 提交历史（`limit` 上限 2000） |
| `repoprism_detail(path, sha)` | 提交详情与原始 diff |
| `repoprism_analyze(path)` | 未提交改动的本地风险分析 |
| `repoprism_remote(path)` | `origin` 的 host / owner / repo（无 remote 返回 `null`） |
| `repoprism_blob(path, file, rev?, size_only?)` | 某个版本下单个文件的内容预览（`size_only` 只报大小、不读内容） |
| `repoprism_impact(path, files?, window?, top?)` | 基于历史共变的可能影响面（**非**语义依赖图；`files` 为空时用当前未提交改动） |
| `repoprism_workspace()` | 已打开的多仓库工作区会话列表 |
| `repoprism_sessions()` | 仓库会话与其上限状态 |
| `repoprism_review_pack(path, max_chars?)` | 提交前复核包（按预算裁剪低优先级 section） |
| `repoprism_blame(path, file, rev?)` | 逐行 blame（按需子进程） |
| `repoprism_hotspots(path, limit?)` | 文件改动热度（按需子进程） |

## 本地 AI（可选）

默认**关闭**。启用后 RepoPrism 会用你本机的模型服务生成变更摘要与提交摘要：

```bash
ollama serve
ollama pull llama3.2
```

然后在桌面应用右上角设置（⚙）里填入 endpoint 与模型名，点「测试连接」确认可达。
未启用时所有 AI 按钮置灰，其余功能不受影响。

## 开发

```bash
# Rust：格式 / lint / 测试
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 前端
pnpm install --frozen-lockfile
pnpm lint && pnpm typecheck && pnpm test && pnpm build

# 只读安全扫描（含扫描器自检）
bash scripts/read-only-guard.sh --self-test
bash scripts/read-only-guard.sh

# 版本号一致性（三处声明：package.json / workspace Cargo.toml / tauri.conf.json）
pnpm release:dry
```

包管理器统一为 **pnpm**（版本以 `.github/workflows/ci.yml` 为准）。
仓库不保留 `package-lock.json`，避免双锁文件让 `--frozen-lockfile` 的判定失去意义。

## 发布

打 `v*.*.*` tag 会触发 [`.github/workflows/release.yml`](.github/workflows/release.yml)，
产出 11 个文件：三平台桌面安装包 + 四目标 CLI 二进制 + 四目标 MCP 二进制
（`repoprism-*` / `repoprism-mcp-*`），**全部是 draft release**，需人工确认后发布。
当前**不做代码签名**（macOS 未公证、Windows 未签名），安装时会有系统警告 —— 这是已知情况。
签名与公证的落地方案（Apple Developer / Developer ID / 公证、Windows OV 证书 / Azure Key Vault 等）
见 [`docs/SIGNING.md`](docs/SIGNING.md)。

当前版本 **0.7.0**，发布历史见 [`docs/RELEASE.md`](docs/RELEASE.md)，
版本变更见 [`CHANGELOG.md`](CHANGELOG.md)。

npm 安装入口 `@repoprism/mcp` 由 [`.github/workflows/npm-publish.yml`](.github/workflows/npm-publish.yml)
在人工确认 draft release 后手动发布：先发 4 个平台包，再发主包。

## 文档地图

| 文件 | 作用 |
|------|------|
| `SPEC.md` | 唯一需求来源，含每条能力的实现状态 |
| `SECURITY.md` | 只读安全模型、威胁模型、CI 扫描说明 |
| `AGENTS.md` | 与 AI Agent 的协作协议与只读宪法 |
| `ROADMAP.md` | 产品血统、编号规则与阶段计划 |
| `CHANGELOG.md` | 版本历史（Keep a Changelog 格式） |
| `docs/RELEASE.md` | 发布流程与人工验收步骤 |
| `docs/SIGNING.md` | 代码签名与公证方案（等证书） |
| `docs/EXPANSION-USER-MANUAL.md` | 扩展落地中需用户本人操作的步骤（客户端联调 / Ollama / 插件上架） |
| `docs/EXPANSION-GROWTH-CARDS.md` | 增长卡 G-01~G-04 状态 |
| `docs/integration-matrix.md` | MCP 客户端联调矩阵（待真实数据） |
| `TASKS/` | 任务卡（血统编号；工程补丁见 `TASKS/patch/`） |
| `ADR/` | 架构决策记录（003 已裁决 A；004 媒体边界） |
