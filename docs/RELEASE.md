# 发布流程

> 面向维护者。产品定位与需求见 `SPEC.md`，只读约束见 `SECURITY.md`。

## 0. 前置条件

| 事项 | 状态 |
|------|------|
| CI 在待发布的提交上全绿（`main`） | 必须 |
| 各 manifest 对齐单一真源 | `pnpm release:dry` 校验 |
| 管理员有仓库 `contents: write` 权限 | 打 tag 需要 |

## 1. 版本 bump（单一真源）

项目元数据有**唯一真源** `project.config.json`：`version`、工具链版本（Node/pnpm）、
平台矩阵（4 个平台的 target / npm 包名 / 二进制名）、MCP 工具数、macOS 最低版本都在里面。
版本号**只改这一处**，其余全是生成物或校验对象。

```bash
# 1) 编辑 project.config.json 的 version（例如 0.7.0 -> 0.8.0）
# 2) 一条命令回写全部 manifest（13 处版本声明 + Cargo.lock 4 成员）
pnpm sync:version
# 3) 校验对齐 + tag 一致性
pnpm release:dry
```

`pnpm sync:version` 会回写：`package.json`、`Cargo.toml [workspace.package]`、
`tauri.conf.json`、`npm/launcher/package.json`（自身 + 4 条 optionalDependencies）、
4 个平台包 `package.json`、`Cargo.lock` 4 个成员。各 crate 自己的 `Cargo.toml` 用
`version.workspace = true` 继承，**不要**改成硬编码。这些字段由同步器独占写入，手工改会被校验拦下。

`scripts/check-versions.mjs` 校验三类东西，任一不过就退出码 1 并逐条列出：

| # | 检查 | 为什么 |
|---|------|--------|
| 1 | 13 处版本声明全部**等于真源** | 过去八处互相一致也能一起改错；改为对齐真源 |
| 2 | workspace 成员继承版本 + `Cargo.lock` 成员版本对齐 | 漏提交锁文件时 `--locked` 构建在打 tag 那一刻炸（v0.2.0 教训） |
| 3 | **配置漂移**：workflow 里的 Node/pnpm 版本、4 平台矩阵、工具数、macOS 10.15、桌面 Intel target 都对齐真源 | 这些过去散在 3 个 workflow + launcher，改一处漏三处；现在是早失败 |

`--expect` / `--expect-ref`（release verify 用）额外要求真源版本等于 tag。
这套校验同时挂在 `ci.yml`（`release:dry`，PR 阶段早失败）与 `release.yml` 的 verify job。

## 2. 更新 CHANGELOG

在 `CHANGELOG.md` 顶部把 `## [Unreleased]` 的内容整理成新版本条目，
并补上日期（`## [0.3.0] - YYYY-MM-DD`），同时留下一个空的 `## [Unreleased]` 段落
（Keep a Changelog 要求这一节始终存在）。

## 3. 提交并打 tag

```bash
git add package.json Cargo.toml Cargo.lock src-tauri/tauri.conf.json CHANGELOG.md
git commit -m "chore(release): v0.3.0"
git push origin main

git tag -a v0.3.0 -m "RepoPrism v0.3.0"   # 必须是 vX.Y.Z，release workflow 只认这个形状
git push origin v0.3.0
```

> **顺序不能反**：先 push 提交、确认 `main` 上的 CI 全绿，**再**打 tag。
> tag 触发的 `release.yml` 只读扫描与版本号校验，不会替你跑 Rust / 前端门禁 ——
> 那些由 `ci.yml` 在**提交**上把关。反过来先把 tag 推出去，
> 就可能给一个 CI 还没绿的提交产出安装包。

> **`Cargo.lock` 必须在改动清单里**：提版本号会让锁文件里四个成员的版本一起变，
> 而 `release.yml` 用 `--locked` 构建 CLI / MCP，锁文件过期会直接失败。
> `pnpm release:dry` 现在会检查这一点（P-06）。

> tag 必须带 `v` 前缀。`release.yml` 里 `--expect-ref` 会自动剥掉 `v` 再比对
> `package.json` 里的版本号。

## 4. CI 自动构建

`.github/workflows/release.yml` 由 tag 触发，分四个阶段：

1. **verify** —— 校验 tag 与三处版本号一致，并跑一次只读扫描（自检 + 真实扫描）
2. **desktop**（needs: verify）—— `tauri-apps/tauri-action` 在 ubuntu / macos / windows
   三平台打包，并把安装包挂到 draft release；**draft release 由这一步创建**
3. **cli**（needs: verify, desktop）—— 用 `softprops/action-gh-release` 挂四个 CLI 二进制：
   - `repoprism-linux-x86_64`
   - `repoprism-macos-aarch64`
   - `repoprism-macos-x86_64`
   - `repoprism-windows-x86_64.exe`
4. **mcp-binaries**（needs: verify, desktop）—— 同样四个目标的 MCP Server 二进制
   `repoprism-mcp-<平台>-<架构>[.exe]`

`cli` 与 `mcp-binaries` 都排在 `desktop` 之后不是偶然：draft release 由 `tauri-action`
创建，两个 job 同时抢建同一个 release 会撞 422。这两个 job 之间可以并列 ——
它们只是往已存在的 release 追加文件，上传互不冲突。

产物共 **12 个文件**：4 桌面安装包（Linux AppImage/DEB/RPM + Windows NSIS/MSI + **macOS Intel `_x64.dmg` 与 Apple Silicon `_aarch64.dmg`** 两个）+ 4 CLI + 4 MCP。
（macOS 两条腿由 `desktop` job 的 `include` 矩阵分别以 `--target` 交叉编译产出。）

### macOS 最低版本（10.15 支持）

Intel 切片（`x86_64-apple-darwin` 的 CLI 与 MCP 二进制）在 `cli` / `mcp-binaries` 两个 job 的
编译步骤显式设置 `MACOSX_DEPLOYMENT_TARGET=10.15`，把 Mach-O 的最低系统版本锁在 **macOS 10.15 Catalina**。
**桌面包**同样覆盖：`desktop` job 单独有一条 `x86_64-apple-darwin` 腿编译 Intel dmg（`_x64.dmg`），
编译前注入同样的 `MACOSX_DEPLOYMENT_TARGET=10.15`，并在 `tauri.conf.json` 的
`bundle.macOS.minimumSystemVersion` 写入 10.15（落到 Info.plist 的 `LSMinimumSystemVersion`）。
背景与依据：

- Rust 对 `x86_64-apple-darwin` 的默认部署目标是 10.12，对 `aarch64-apple-darwin` 是 11.0；
  Apple Silicon 机器从 11.0 起，本就不存在 10.15，故 arm64 切片无需也无法设更低。
- 本项目关掉了 ureq 的 TLS（`default-features=false`），依赖树无 `ring` / `security-framework` /
  `libgit2` 等 C 库，git 走 spawn 系统命令。没有 C 对象把部署目标抬高，所以锁 10.15 可靠生效。
- 每个 Intel 切片编译后会跑 `scripts/check-macos-minos.sh`，用 macOS 自带 `vtool -show-build`
  解析 `LC_BUILD_VERSION` 的 `minos` 并断言 `≤ 10.15`；SDK 升级若悄悄抬高下限，CI 会变红拦截。
- `npx` 入口的 Node 要求是 18/20——macOS 10.15 上可装的最高 Node 就是 20，Node 22+ 需 11.0+，
  这已在 README「系统要求」表说明。独立二进制不依赖 Node。

#### 桌面 App 黑屏的真正原因：前端 JS 语法目标（易与上面的 Mach-O 混淆）

Mach-O 的 `minos` 只决定**可执行文件能否被系统加载**；界面能否渲染是另一回事——由 WebView 解析前端
bundle 的能力决定。这两者必须分别处理。

`vite.config.ts` 若不设 `build.target`，Vite 8 默认 `baseline-widely-available`
（= `['chrome111','edge111','firefox114','safari16.4']`），产物会保留 `?.` / `??` 等 ES2020 语法。
macOS 10.15 自带的 WKWebView ≈ **Safari 13.0**（出厂 13.0，最高可升级到 14.1），
其中 `?.` / `??` 直到 Safari 13.1 才支持——13.0 解析整个 bundle 直接 `SyntaxError`，
React 从未挂载，深色背景（`#0b0f17`）下就是一个**纯黑空窗**。这就是"桌面 App 一片漆黑"的根因，
与 Mach-O 部署目标无关。

修复：`vite.config.ts` 显式设 `build.target: "safari13"`，让 Oxc 把现代语法降级。
该值纳入 `project.config.json` 的 `desktop.viteBuildTarget` 单一真源，并由 `check-versions.mjs`
校验防回退（若有人改回 `esnext`/高版本，PR 阶段即红）。验证方式：构建后用 acorn 以
`ecmaVersion: 2019`（= Safari 13.0 语法能力）解析产物，必须通过。

## 5. 人工验收（必做）

产物是 **draft**，不会自动发布。发布前请：

1. 下载三个平台的桌面安装包，各装一遍，打开仓库看四个视图是否正常
2. 下载至少一个 CLI 二进制，`repoprism inspect . --json` 与 `repoprism skill --print` 各跑一次
3. 下载一个 MCP 二进制，`echo '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | ./repoprism-mcp`
   应列出 **12 个**工具名（含 `repoprism_impact` 与新增的 `repoprism_workspace` /
   `repoprism_sessions` / `repoprism_review_pack` / `repoprism_blame` / `repoprism_hotspots`）
4. 确认 Release 说明与 `CHANGELOG.md` 一致

**v0.4.0 另需看一眼的新能力**：桌面端的多仓库切换条（同时开两个仓库、点标签切换、点 × 关闭后焦点落到相邻标签）、CLI 的 `repoprism blob . --file <路径> --json`、MCP `tools/list` 应列出 **6 个**工具（`repoprism_blob` 是新增的那个）。

**未签名提示**：当前不做代码签名（缺 Apple Developer 证书与 Windows 代码签名证书），
macOS 会报「无法验证开发者」、Windows 会报 SmartScreen 警告。这是已知情况，
不要因为警告就以为产物坏了。

## 6. 发布 npm 包（人工闸门，独立于 draft release）

draft release 人工验收通过后，再到 Actions 页手动触发 `npm-publish.yml`：

1. 确认 Secrets 中有 `NPM_TOKEN`（npm automation token，具 publish 权限）
2. 输入本次版本号（须与八处声明一致）与产出二进制的 release run id
3. 工作流会下载 4 个 MCP 二进制 artifact → 组装平台包 → 先发 4 个平台包 → 再发主包
4. 验证：`npm view @repoprism/mcp dist-tags.latest` 与干净容器 `npx -y @repoprism/mcp` 握手返回 12 tools

> npm 一旦 publish 立即生效且不可覆盖，所以这道手动闸门不能省。
> 发错版本用 `npm deprecate @repoprism/mcp@<ver> "use <next>"`，**不要 unpublish**。
> 详见 `.github/workflows/npm-publish.yml` 顶部注释。

## 7. 发布后

- 手动把 draft release 点成 published
- P1：Homebrew tap / winget manifest
- P1：补代码签名与 macOS 公证（需要证书与 secrets，属独立任务卡）

## 版本号约定

遵循 SemVer：

- `v0.x.y`：MVP 阶段，API 可能变动
- `v1.0.0`：API 稳定，只读宪法冻结

**文档版本与产品版本无关**：`SPEC.md` 顶部的文档版本号不随产品版本变化，
它只标记规格本身的修订（见 `SPEC.md` 开头说明）。

## 发布历史

| 版本 | 日期 | tag | 内容 |
|------|------|-----|------|
| 0.6.0 | 2026-11-28 | `v0.6.0` | `PR #5` npm 发布验证假失败修复（version 端点探测）；`PR #6/#8/#9` macOS 10.15 支持（CLI/MCP/桌面 Intel 二进制锁定 + minos CI 校验 + Windows shell 修复）；`PR #7` 版本统一升 0.6.0；本次引入 `project.config.json` 单一真源 + 同步/校验脚本 + **macOS Intel 桌面 dmg（`_x64`）**。 |
| 0.4.0 | 2026-10-10 | `v0.4.0` | `TASK-019` + `P-11`：多仓库工作区（会话表 + 切换条 + MCP 长驻复用）、blob 只读预览接进 CLI 与 MCP（CLI `blob` 子命令 / MCP 第 6 个工具）。同批产出 `ADR/003`（PR/MR 视图的出网边界，**提案**待批准），并裁决 `repoprism open --view` 延后。tag 打在 `bdc680e`；release run **38029950934**，**Status Success，8m 32s**，**12 个 job 腿全部 success**（verify 含「Version must match the tag」与「Read-only guard」/ desktop 3-of-3 / cli 4-of-4 / mcp-binaries 4-of-4），全部 `--locked` 构建通过 ⇒ `Cargo.lock` 与版本号同步 |
| 0.3.0 | 2026-10-10 | `v0.3.0` | `TASK-018` + `P-07` / `P-08` / `P-09` / `P-10`：引用缓存、本地模型出网边界的真实覆盖、worktree / stash / 进行中状态、**blob 只读预览**（图片对比 / 字节预览 / 按版本看文本）。**SPEC 优先级表里不再有未实现的 P0**。tag 打在 `cfc20a9`；release run **38017284575**，**Status Success，8m 51s**，**12 个 job 腿全部 success**（verify 10s / desktop 3-of-3 / cli 4-of-4 / mcp-binaries 4-of-4），全部 `--locked` 构建通过 ⇒ `Cargo.lock` 与版本号同步 |
| 0.2.0 | 2026-10-09 | `v0.2.0` | 首次实际发布：`004` + `005` 批次（变更分析、外部集成、发布硬化、本地 AI 摘要层、MCP 扩展、虚拟滚动）。`release.yml` 首跑 **Status Success**（9m 2s，12 个 job 腿全部完成） |
| 0.1.0 | — | — | **从未发布**：`CHANGELOG.md` 保留了这一段的开发记录，但没有打过 tag，也没有产出过安装包 |

> 首个可下载版本是 v0.2.0。0.1.0 的条目仅作历史记录，不要用它去对 Release 页面。
>
> v0.2.0 / v0.3.0 / v0.4.0 的 draft release 都需人工点发布才会对外可见；
> **draft 只有有写权限的人能看到**，所以「11 个附件是否齐全」这一步无法由外部核验
> （`v0.3.0` 已实测：匿名 API 查 `/releases/tags/v0.3.0` 拿不到 `name`、附件数为 0，
> 与 v0.2.0 记录的情况一致），必须登录后在 Releases 页面确认。
>
> **三个 draft 至今一个都没人工点发布**（截至 2026-10-10）。
> 这意味着「发布」这个动作目前只产出了谁也下载不到的草稿 ——
> **在把旧的 draft 处理掉之前，再打 tag 的收益接近零**（新能力对外不可见，
> 而 draft 越积越多只会让 Releases 页面更乱）。

## 已知缺口

| 缺口 | 影响 |
|------|------|
| 无代码签名 | 用户安装时看到系统警告 |
| draft 附件清单无法从外部核验 | draft release 只有有写权限的人可见，仓库外的人（包括匿名 API）看不到附件列表 |
| **`ubuntu-latest` 将于 2026-10-19 迁移到 Ubuntu 26** | `v0.3.0` 的 run 38017284575 报出这条 notice（每个 ubuntu job 一条）。v0.3.0 与 v0.4.0 两次发布都仍在 Ubuntu 24 上完成（v0.4.0 → run 38029950934 亦为 12 腿全 success）；**2026-10-19 之后的第一次发布会换基础镜像**，Linux 安装包（AppImage / deb）需重新人工验一遍。另有 macOS arm64 runner 的排队变长提示，只影响耗时 |
| GitHub Actions 的 Node 20 弃用告警 | `v0.2.0` 与 `v0.3.0` 两次跑都报出 **12 条** warning（同样的几个 action）：`actions/checkout@v4` / `actions/setup-node@v4` / `pnpm/action-setup@v4` / `softprops/action-gh-release@v2` 仍面向 Node 20、被强制跑到 Node 24。**升版前必须先确认各 action 的新版本号存在**，盲升会当场打断发布链路 |
| 无自动更新（updater） | 用户需手动下载新版本 |
| `productName` 仍是 `repoprism-app` | 安装包与窗口标题显示的是这个旧名，与产品名 `RepoPrism` 不一致；`AGENTS.md` 规定命名由人类主导，一直没擅自改 |
