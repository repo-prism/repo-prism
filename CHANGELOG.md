# Changelog

本项目遵循 [Keep a Changelog](https://keepachangelog.com/) 与 [SemVer](https://semver.org/)。
版本与关键参数的**唯一真源是 `project.config.json`**；`pnpm sync:version` 回写全部 manifest，
`pnpm release:dry`（内部调用 `scripts/check-versions.mjs`）校验所有声明与 workflow 参数对齐真源。

## [Unreleased]

### Verified

- **客户端实机联调**：Cursor MCP 联调（12 工具列表 + `repoprism_inspect` 真实调用）与 Claude Code 插件 `claude plugin validate` 均由用户实机校验通过；回填 `docs/integration-matrix.md`、用户手册 §2/§4 与增长卡 G-01。Claude Desktop 与 marketplace 上架仍待用户。

### Added

- **插件上架操作手册**（`docs/PLUGIN-PUBLISH-MANUAL.md`）：覆盖自建 marketplace（GitHub 托管，push 即发布）与 Anthropic directory 两条路线的逐步命令、上架前检查、排错表与验收清单；顺带把 README / demo-script / RELEASE 人工验收中残留的「7 工具」口径统一为 12（`landing-runbook` / `metrics-baseline` 作为历史里程碑记录保留当时数字）。

## [0.7.0] - 2026-11-29

### Fixed

- **旧版 Git 打不开仓库**：`Git::open` 原先一次性请求 `rev-parse --path-format=absolute`，该选项从 Git 2.31 才有；旧版把它当未知选项回显到 stdout，污染三行布局解析并报 `not a git repository: --path-format=absolute`。改为只请求三个老版本即支持的查询，相对路径由本地词法规范化补齐；`spawn` 次数仍为 1。新增子进程回归测试（PATH 注入的假 git 拒绝新选项）与布局解析单测。

### Added

- **桌面端文件夹选择**：顶栏新增「选择文件夹…」按钮（Tauri native dialog），支持拖拽目录/文件到窗口打开（`dragDropEnabled`）、最近打开历史（localStorage，可单条移除/清空）、`Cmd/Ctrl+O` 与 `F5` 快捷键。
- **打开前预检与友好错误（预案）**：新增 `pathprobe` 模块，在启动 Git 子进程前识别远程地址、路径不存在、不是目录、权限不足、空输入；低版本 Git 只告警不拦截；仓库会话判定复用会话表，不增加首屏子进程。错误提示按原因给中文标题与下一步建议，技术原文折叠展示。
- **环境诊断**：设置面板新增「环境诊断」，展示 Git 版本与最低要求、平台/架构、会话表占用，便于用户自助排障与报障。

### 扩展（施工图第一批 ~ 第五批）

- **MCP 工具 7 → 12**（TASK-021/022/023）：新增 `repoprism_workspace`（worktree/stash/进行中状态）、`repoprism_sessions`（进程内已开仓库）、`repoprism_review_pack`（一次调用编排状态+风险+影响面+提交，带 `max_chars` 预算截断）、`repoprism_blame`（逐行归属）、`repoprism_hotspots`（历史文件热度）。工具数真源 `project.config.json.mcp.toolCount` 同步 7→12，CI 冒烟断言同步。
- **Blame / 文件热度 / 跨提交 Diff**（TASK-022/023/024）：core 新增 `Git::blame()` 与 `Git::hotspots()`（各恰好 1 次子进程、按需命令、不进快照），CLI 新增 `blame` / `hotspots` 子命令，桌面端新增三个按需面板（逐行归属、文件热度、比较差异）。
- **UI 接线测试**（P-14）：假 invoke 钉住新增 API 入口的参数转发与字段校验（+5 测试）。
- **ADR-003 裁决为 A**：PR/MR 视图暂不实现，TASK-020 关闭；US-10 维持 `[待实现]` 属主动决策。ADR-004 定义媒体临时文件边界。
- **音视频播放（TASK-025 / ADR-004，桌面端独占）**：core 新增 `MEDIA_CAP_BYTES = 50 MiB` 与 `Git::write_blob_to()`（先量后读、按块流式写盘、超限恰好 1 次子进程且不建文件）；桌面端新增 `stream_blob` 命令，临时文件写在系统临时目录、按文件动态授予 `asset://` scope，重播/切仓库/退出即清理；预览面板只对音视频扩展名显示「播放」，不自动播放。CLI / MCP 不暴露该命令，`MAX_PREVIEW_BYTES` 仍为 4 MiB。验收含 ffmpeg 1 秒视频往返、ffprobe 解码、超限反证与仓库状态未变断言。
- **版本与增长物料**：Claude Code 插件清单纳入版本真源（13→14 处），plugin.json 0.5.0→0.6.0；`sync-version` 自动同步；需用户本人操作的步骤见 `docs/EXPANSION-USER-MANUAL.md`。

## [0.6.0] - 2026-11-28

### Fixed

- **npm 发布验证假失败**：`npm view` 查完整 packument（CDN 传播数分钟），publish 后立即验证会误报 404 使 job 失败。新增 `scripts/npm-published.sh` 改查 version 元数据端点（即刻可读），幂等探测与最终验证全部改用它，验证加 12×10s 有界重试。
- **桌面 App 在 macOS 10.15 黑屏**：`vite.config.ts` 未设 `build.target`，Vite 8 默认 `safari16.4`，产物残留 `?.`/`??` 等 ES2020 语法，10.15 的 WKWebView（Safari 13.0）解析失败、React 不挂载、深色背景空窗。显式设 `build.target: "safari13"` 降级语法；该值纳入 `project.config.json` 真源并由 `check-versions.mjs` 校验防回退。与 Mach-O `minos` 是两件独立的事（前者管界面渲染、后者管可执行文件加载）。

### Added

- **macOS 10.15 支持**：Intel 二进制（CLI + MCP）显式锁定 `MACOSX_DEPLOYMENT_TARGET=10.15`；新增 `scripts/check-macos-minos.sh` 在发布 CI 用 `vtool` 校验 Mach-O minos ≤ 10.15，防止 SDK 升级悄悄抬高最低版本。README 新增「系统要求」表。
- **macOS Intel 桌面安装包**：`desktop` job 新增 `x86_64-apple-darwin` 腿，用 `--target` 交叉编译产出 `_x64.dmg`（此前只有 `_aarch64.dmg`，10.15 的 Intel 机器无桌面包可装）；该腿同样锁 `MACOSX_DEPLOYMENT_TARGET=10.15`，`tauri.conf.json` 写入 `bundle.macOS.minimumSystemVersion=10.15`。
- **单一配置真源**：新增 `project.config.json` 作为版本/工具链/平台矩阵/工具数/macOS 最低版本的唯一真源；`scripts/sync-version.mjs`（`pnpm sync:version`）一键回写 13 处版本声明 + Cargo.lock；`scripts/check-versions.mjs` 从「八处互相一致」升级为「全部对齐真源 + workflow 配置漂移校验」，并挂进 ci.yml 早失败。

## [0.5.0] - 2026-11-28

### Added

- **npm 一键安装入口**：`npx -y @repoprism/mcp` —— 新增主包 `@repoprism/mcp` 与 4 个
  `@repoprism/mcp-<平台>` 平台包（`optionalDependencies` 按 os/cpu 自动选择，
  无 postinstall、不下载、不联网）。发布由 `npm-publish.yml` 手动触发，与 draft release 解耦。
- **第 7 个只读工具 `repoprism_impact`**：基于**历史共变**估计改动的影响面 ——
  取最近 `window`（默认 200）个提交的 `--name-only`，统计与查询路径同现过的文件。
  100% 本地只读；明确声明**不是语义依赖图**，不回答调用链/接口依赖、不检测遗漏依赖。
  线格式由新契约 `contracts/impact.json` 约束。
- **Claude Code 插件 + 自建 marketplace**：`repo-prism-plugin/` 提供
  `/repo-prism:check-blast-radius` 与 `/repo-prism:review-readonly` 两条只读命令；
  `.claude-plugin/marketplace.json` 支持 `claude plugin marketplace add` 免费安装。
- **MIT LICENSE 文件**：仓库根目录补齐，与 Cargo.toml / npm 包声明对齐。
- 版本闸门从三处扩到**八处**，并验证篡改任一处即失败。

### Changed

- README 顶部改为可复制的三客户端 MCP 配置；新增能力边界诚实声明。
- SPEC 新增 US-11（影响面估计），US-6 工具清单更新为 7 个。

## [Unreleased]

### Added

- **跨语言线格式闸门**（工程补丁 P-12 建立，P-13 推广到全部受管模型）
  - 这些模型的 JSON 是三处消费者的共同契约（桌面端 / CLI / MCP），而前端
    `src/lib/*.ts` 里那份类型是**手抄**的 —— 双方没有任何编译期联系。
    P-11 补的 Rust 侧线格式测试拦得住「Rust 序列化成什么」，拦不住
    「前端那份已经跟 Rust 分叉了」
  - 唯一事实来源是 `contracts/*.json`：由 Rust 侧（serde）生成，由 TypeScript 侧
    逐项比对。受管模型现在有四个：`RepoSnapshot`（首屏）/ `WorkspaceInfo` /
    `ChangeAnalysis` / `BlobPreview`
  - 更新 contract 文件需要明确执行一条 `--ignored` 的 Rust 用例 ——
    **CI 不会替你更新**（与 `tests/scale.rs` 的诊断基准同一个约定）
  - P-13 把它从「为一个模型手写」变成「一套机制」：字段集合、每个字段的 JSON
    类型、可空性、嵌套形状、数组元素形状全部由**样本推导** —— 新增一个受管模型
    是加数据，不是再抄一遍生成器与解析器
  - 可空性不写在清单里，而是**把该字段换成 `null` 再问 serde 能不能反序列化**：
    「Rust 把 `String` 改成 `Option<String>`」会自动改变 contract，不用人记得同步
- **三个首屏入口都过严格解析**：`inspectRepo` / `getWorkspace` / `analyzeChanges`
  会把后端返回的东西按 contract 校验一遍，不符就抛 `WireContractError`
  （三个调用点都有 `catch`，显示成一行提示，而不是静默渲染出一块空白）
- **即使只有字段集合对了但某处的数字是另抄的，现在也会红**：界面上那句「超过 4 MiB」
  此前与 Rust 的 `MAX_PREVIEW_BYTES` 是两个独立的数，改一个另一个不会跟着变

### Known gaps（这条闸门管不到的，写在明处）

- **枚举的「全部取值」只能手写清单**（serde 没有运行时反射）：给 `ChangeKind`
  加一个变体而 Rust 侧的取值清单没同步 ⇒ contract 不变、测试**不红**。
  tagged union 的**新增变体**同理
- 但 union **字段**有启发式兜底：某个对象字段含 `kind` 键却没登记为 union，
  生成 contract 时会直接 panic 提示去登记 —— 免得它静默退化成普通对象
- **字段的 TypeScript 类型**（`string` 还是 `number`）仍是手抄的：contract 只校验
  JSON 类型。改了会在运行时被拒（不静默），但不会在编译期红
- contract 文件会被打进前端产物（运行时判据必须在运行时可用）。四个文件合计
  约 12 kB，产物由 255 kB 增至 267 kB（gzip +3 kB）

## [0.4.0] - 2026-10-10

**v0.4.0 收掉 US-9（多仓库）**，并把 v0.3.0 只建在桌面端的 blob 只读预览铺到
CLI 与 MCP。与 v0.3.0 相比：可以同时打开多个仓库、用上方标签切换；Agent 侧
（`repoprism blob` / `repoprism_blob`）第一次能读到文件内容 —— 此前 CLI 只有
三条数据命令、MCP 只有五个工具，都不含 blob。

两处**刻意不改**：`repoprism open --view` 明确延后（三条前置条件一条都不满足，
理由写进 `SPEC.md`），US-10（PR/MR 视图）交给 `ADR/003` 提案待批准 ——
它要引入项目第一次的非回环出网，而现有只读扫描器对第二个二进制基本失效
（`Command::new("gh")` 的 7 个写子命令只拦住 1 个）。

### Added

- **多仓库工作区**（`TASK-019`，US-9）
  - 可以同时打开多个仓库，界面上方是仓库切换条，标签可点、可关
  - 会话表按**已解析的仓库根**索引：同一个仓库的四种写法（根 / 子目录 /
    符号链接 / 符号链接下的子目录）实测都解析成同一个绝对路径，因此是**一个**会话，
    不是两个各缓存一份引用
  - **有上限**（默认 8 个），超出按最久未用淘汰。淘汰只丢缓存，不丢正确性 ——
    被淘汰后再打开只是重新读一遍引用，退化的方向是「多起一个子进程」
  - **关闭是真的放掉**：连该仓库记下的所有别名一起清，而不是从界面上隐藏
  - **不持久化**：重启后不恢复上次打开的仓库列表（那需要把访问过的路径写进配置）
  - 切回已打开的仓库**不重新读取**（数据在内存里），要重读点「刷新」
  - MCP 长驻进程复用同一张表：连续调用同一仓库省掉每次的 `rev-parse`；
    失效判据仍是引用内容指纹，与桌面端同一套
- **命令名一致性的闸门** `scripts/check-invoke-names.mjs`（`pnpm check:commands`，已进 CI）
  - 前端 `invoke("...")` 的字符串必须能在后端 `generate_handler!` 的名单里找到。
    命令名是**字符串**，两端没有编译期联系：只改一边的话 fmt / clippy / 测试 /
    build 全绿，只有用户点了那个按钮才在运行时炸 —— 而 UI 接线层正好是
    全项目唯一没有自动化测试的地方
  - 它**抓不到**参数名与参数类型（`{ filePath }` ↔ `file_path` 这类），那要真跑；
    脚本只守「名字存在」这一层，边界写在文件头部
- **blob 预览接进 CLI 与 MCP**（工程补丁 P-11）
  - CLI：`repoprism blob . --file <路径> [--rev <版本>] [--size-only] [--json]`，
    与其它三条数据命令共用同一个 JSON 信封
  - MCP：新增第 6 个只读工具 `repoprism_blob`（`size_only` 同义）
  - **`--size-only` / `size_only` 是「先量后读」里「量」的那一半单独暴露出来**：
    1 次子进程、只报大小，**一个字节都不读**。这也是 `blob_size()` 的第一个
    生产调用方 —— 此前它只有测试在调
  - 人类可读输出刻意**不**把图片 base64 打到 stdout（那是给程序用的）
- **`BlobPreview` 的线格式第一次有了测试**（P-11）
  - 此前只测 Rust 结构，**没有任何测试断言过它的 JSON 形状**，而桌面端 / CLI /
    MCP 三处拿到的都是 JSON，前端 `src/lib/api.ts` 里那份 `BlobKind` 是手写的
  - 改一个 `rename_all` 或字段名会 Rust 全绿、UI 静默变空白。现在钉住了：
    字段集合、5 个 tag 的 snake_case 形状、`content` 必须是可解码 base64、
    JSON 往返无损
  - 顺带钉住两个同名的 `size`：外层是**仓库里那个文件**的字节数，
    LFS 指针里那个是**它指向的对象**的大小，两者不是一回事

### Changed

- **桌面端由「一个仓库会话」换成「一张会话表」**（`TASK-019`）：
  `AppState` 的 `Option<RepoSession>` 变成 `Arc<RepoSet>`。既有命令的签名一字未改
  （都还带 `path`），因此前端除了新增的两个命令外不需要适配。
- **命令在表锁之外执行**：表只负责交出 `Arc<Git>`，于是不同仓库的命令不再互相阻塞
  （TASK-018 那把锁是把所有命令串起来的）。
- **MCP 工具数 5 → 6**（`repoprism_blob`）。
- **`repoprism open --view` 明确延后**，并把理由写进 `SPEC.md`（P-11 裁决）。
  三条前置条件目前一条都不满足：桌面应用从未发布（两个 Release 仍是 draft）、
  应用侧还没有接受「定位到哪个视图」的参数、`productName` 仍未定。
  三条不齐时写出来的 `open` 只有「应用未安装」这一条路径能被验证。

## [0.3.0] - 2026-10-10

**v0.3.0 把 SPEC 优先级表里最后一条 P0 收掉了**（P-10 blob 只读预览），
并顺带补上了 v0.2.0 之后累积的四张卡：`TASK-018`（引用映射跨调用缓存）、
`P-07`（本地模型 HTTP 路径的真实覆盖）、`P-08`（出网边界：代理不得改道）、
`P-09`（worktree / stash / 进行中操作状态）。

与 v0.2.0 相比，桌面端的能力变化：仓库状态角标（合并 / 变基进度 / 摘取 / 回退 / 二分）、
worktree 与 stash 列表、**点开变更文件即可看内容**（图片对比、十六进制转储、
按版本看文本、LFS 指针只识别不下载）。**打开仓库的成本也降了**：
开仓库四条命令由 13 次子进程降到 8 次。

### Changed

- **首屏读取路径的子进程次数减半**（`ADR-002` / `TASK-017`）

  | | 前 | 后 |
  |---|---|---|
  | `snapshot()` | 5 次 | **2 次** |
  | `snapshot()` + `commits()` | 7 次 | **4 次** |

  - 分支、标签、ref 映射由**三次** `for-each-ref` 合并为**一次**
  - 分支名与 HEAD 改从 `status --porcelain=v2 --branch` 的
    `# branch.head` / `# branch.oid` 头部行取，省掉 `symbolic-ref` 与 `rev-parse HEAD`
  - **行为逐字保持不变**：既有 16 个 `snapshot` 集成测试（含分离头指针、无提交仓库、
    上游 ahead/behind）全部通过
- **桌面端改为复用同一个仓库会话**（`TASK-018`）：七条仓库命令不再各自 `Git::open`，
  而是共享 `AppState` 里的一个 `RepoSession`。
  打开仓库的四条命令（快照 / 提交 / 分析 / 远端）从 **13 次子进程降到 8 次** ——
  原本同一份引用被读了三次。**前端一行未改**（命令名与参数不变）。
- **本地模型请求显式不使用环境代理**（P-08）：`summarizer.rs` 不再调用
  `ureq::get` / `ureq::post` 这两个顶层便捷函数（它们构造的是默认 agent，
  从调用处**看不出作者有没有考虑过代理**），改为 `local_agent()` 显式构造，
  且**刻意不调用** `AgentBuilder::proxy_from_env()`。
  运行时行为不变（实测 ureq 2.12.1 的默认 agent 本就不改道回环请求），
  但这条安全要求现在写进了代码并被测试钉住，而不是依赖某个库版本的默认值。

### Added

- **机器无关的性能门禁**：`Git::spawns()` 暴露本实例发起的子进程次数，
  `tests/perf.rs::spawn_counts_are_pinned` 逐方法钉住次数。
  实测显示耗时几乎完全由子进程数决定（4 万提交仓库上的 `for-each-ref` 与
  不读仓库的 `git --version` 耗时量级相同），而毫秒阈值会随 runner 抖动。
- **规模诊断基准** `crates/repo-prism-core/tests/scale.rs`（`#[ignore]`，不进 CI 常跑）：
  按 1k / 10k / 40k 提交扫描 `snapshot()` / `commits()`，逐个拆解子命令，
  并用 A/B 序列对比测量合并收益。保留「改动前」的 argv 序列作为可重测的对照。
- **`ADR/002`**：Git 后端演进决策 —— **否决**把系统 Git 换成 `gix`，
  理由与「什么条件下重估」都写进了文档。
- **引用映射的跨调用缓存**（`TASK-018`，`Git::open_cached`）
  - 把 `snapshot() + commits()` 从 4 次子进程降到 **3 次**（`ADR/002` 预留的那一步）
  - **缓存是显式开启的**：`Git::open` 的行为与逐次成本逐字不变，
    因此 `perf.rs::spawn_counts_are_pinned` 那条「与状态无关」的门禁**一字未改**
  - 失效判据不是文件时间戳，而是**哈希 git 用来解析引用的那几份数据本身**：
    每次 `refs()` 先算一个内容指纹，逐位相同才复用
    （实测依据：`git update-ref` 改写已存在的松引用时**连文件大小都不变**，
    只有 inode 与内容变；多数文件系统的时间戳粒度到秒，判不出来）
  - 指纹覆盖 `HEAD`（链接工作树下每个工作树各一份）+ `packed-refs`
    + `refs/{heads,tags,remotes}/**` 的**相对路径与内容**，
    后三者分别对应「换分支」「删一个已打包的引用」「分支改名」这三类只改一处数据的变动
  - 读失败或引用数据超出 4 MiB 即**放弃缓存、每次重读** ——
    退化的方向永远是「多起一个子进程」，不是「用一份可能过期的数据」
- **引用缓存的失效测试**（`TASK-018`，`crates/repo-prism-core/tests/cache.rs`，12 项）
  - 1 条断言**缓存确实命中**（第二次 `snapshot()` 只起 `status` 一次）；
    没有它，「指纹每次都在变」这种退化会让下面所有失效用例照样通过
  - 7 条断言**引用一变必须失效**，每条同时验「结果正确」与「确实重读了」：
    新建分支 / 新建标签（并验到提交角标）/ 删除分支 / 分支改名 /
    分支被移回旧提交 / 松引用被打包 / **删除一个已打包的引用**
  - 另 4 条边界：工作区状态从不走缓存、不开启缓存时行为不变、
    链接工作树（`refs` 取 common 目录、`HEAD` 取 per-worktree 目录）也在缓存范围内
  - **失败路径已实测**：6 个探针逐个破坏实现，6/6 被对应用例抓住。
    其中「漏掉 `packed-refs`」第一次**没被抓住**，据此补出了一条真实用例
- **本地模型 HTTP 路径的真实覆盖**（工程补丁 P-07，
  `crates/repo-prism-core/tests/summarizer_http.rs`）
  - 用 `std::net::TcpListener` 在 127.0.0.1 上起 stub（**不引新依赖**），
    让 `list_models` / `generate` / `summarize` 真实走一遍 TCP → HTTP 解析 → JSON 取值
  - 覆盖四条降级路径：端口无人监听 / 5xx / 非法 JSON / 空白或缺失的 `response`
  - 断言请求的方法、路径、`Content-Type`，并把请求体反序列化后逐字段核对
    （`model` / `stream: false` / `prompt` / `options.temperature`）
  - 「出网 body 只含相对路径」这条不变式改由**读请求体**直接断言
- **与 Ollama 官方 API 文档的字段契约核对**（工程补丁 P-08，
  `crates/repo-prism-core/tests/summarizer_contract.rs`）
  - 输入**逐字取自**官方 `docs/api.md` 的响应示例，而不是我们自己编写 ——
    这是 P-07 无法覆盖的盲区：响应形状自编时，字段名写错会**两边一起错**、测试照样绿
  - 覆盖 `generate` 的 `response` 与非流式全字段（`context` / `total_duration` /
    `eval_count`…）、`list_models` 的 `models[].name` 与嵌套 `details`
  - 含一条反向用例：字段名不是 `response` 时必须取不到正文，**证明上一条断言真的在核对字段名**
  - 多行 NDJSON 必须整体判为失败，而不是截取第一行当摘要
- **本地模型出网边界：环境代理不得改道回环请求**（工程补丁 P-08，
  `crates/repo-prism-core/tests/summarizer_egress.rs`）
  - `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` 会**改写连接目标**：一旦被遵循，
    endpoint 上写着的回环地址就不再是实际连接目标，`validate_endpoint` 的 host 校验形同虚设
  - 测试先把代理指向一个**已确认无人监听**的端口（并清掉 `NO_PROXY` 这条豁免通道），
    再断言请求仍到达回环 stub —— 于是「用了代理」必然导致红，绿与红被彻底分开
  - 同时断言请求行是 origin-form 而非代理用的 absolute-form
- **回环 HTTP stub 抽为共用模块** `crates/repo-prism-core/tests/common/stub.rs`：
  非阻塞 `accept()` 继承 `O_NONBLOCK`、`Connection: close` 这两个坑**只保留一份**，
  由 `summarizer_http` 与 `summarizer_egress` 共用
- **进行中的操作状态**（工程补丁 P-09，`RepoSnapshot.state`）
  - 覆盖合并 / 变基 / 摘取 / 回退 / 二分五种「进行中」状态，变基另带
    `step` / `total` 进度（取自 `rebase-merge/msgnum` 与 `end`）
  - **零子进程**：判据是 `<git-dir>` 下标志文件的存在性，一次进程都不起，
    因此它挂在 `snapshot()` 里而**快照仍是恰好 2 次子进程** ——
    `perf.rs::spawn_counts_are_pinned` 一字未改
  - 无操作是 `state: null`，**不是**某个表示「干净」的变体 —— 与 `head.upstream`
    同构：「没有进行中的操作」是一个缺失，不是一个取值
  - 状态优先级按**最具体的标记优先**排（`rebase-merge` → `rebase-apply` →
    摘取 → 回退 → 合并 → 二分）。顺序由真实夹具实测确定：摘取与回退冲突时
    **不会**顺带留下 `MERGE_HEAD`（本卡实测的第一个问题）
  - 只观测、不干预：不执行 `merge` / `rebase` / 摘取 / 回退 / 提交的任何写子命令
- **worktree 与 stash 列表**（工程补丁 P-09，`Git::workspace()`）
  - `worktree list --porcelain` + `stash list`，合起来 **2 次子进程**
  - 刻意**不并入** `snapshot()`：那会让快照的次数随「要不要这两块」变化，
    那条门禁就不再是契约
  - 前端**默认折叠、展开才取** —— 不展开就不付这两次成本
  - stash 只列条目，**不展开内容**（`git stash show` 属 US-3 范畴）
- **工作区状态与列表的测试**（工程补丁 P-09，`tests/workspace.rs`，11 项 + lib 内 14 项纯函数）
  - 夹具**真的跑 git 去制造**每一种状态：真建分支、真造冲突、真建链接工作树、真 stash
  - 覆盖裸仓库与分离头指针的工作树（`porcelain` 里**没有** `HEAD` 行，解析器已容错）、
    锁定标记、stash 说明里含中文与空格（故用 `\x1f` 分隔字段，不按冒号切）
  - **失败路径已实测**：Rust 侧 9 条 + 前端侧 4 条探针逐个破坏被测逻辑，13/13 变红。
    其中「状态探测改成起一次子进程」会让 perf 门禁红 —— 它证明「不引入子进程」
    这条真的被门禁看着，而不只是注释里的一句承诺
- **前端工作区展示**（P-09）：`RepoStateBadge`（状态角标，变基显示「N/M」）、
  `WorkspacePanel`（工作树 / stash 列表，默认折叠）、`src/lib/workspace.ts`
  的纯函数 + 14 条断言
- **blob 只读预览**（工程补丁 P-10，`US-3` 剩余部分）
  - **图片对比与预览**：PNG / JPEG / GIF / WebP / BMP / SVG。
    新增与删除看单张，**修改看「旧 vs 新」并排**
  - **字节预览**：未知二进制给前 512 字节的十六进制转储，并保留真实大小
  - **按版本查看任意文件的文本**：从提交详情里点开即看该版本的内容
  - **先看大小、再决定读不读**：超过 4 MiB 的 blob **一个字节都不读**，
    只回大小与 `too_large`
  - 只用 `git cat-file`（plumbing）。**实测三条前提**：不触发 smudge filter、
    不触发 hook、不联网。绝不写 `--textconv` / `--filters`
  - 输入一律带 `--` 分隔，并额外拒绝以 `-` 开头的版本与路径
    （`-weird:f.txt` 不带 `--` 会被当成 `unknown switch 'w'`）
  - **LFS 指针识别但不下载**：展示 `oid` 与原始大小，不调 `git lfs`
  - **SVG 只经 `<img>` 的 data URL 渲染**，绝不内联（内联 SVG 会执行脚本）
  - **不在 diff 里自动预览**：必须点击才取，避免每条变更各起子进程

### Fixed

- **`-s` 成功不等于它是文件**：`git cat-file -s -- <rev>:<dir>` 对**目录**也返回数字
  （实测 29）且退出码 0。判据改为只有 `cat-file blob` 真正取到字节才算文件，
  目录返回明确错误（P-10）
- `ref_map()` / `branches()` / `tags()` 原先各自发起一次 `for-each-ref`，
  读的是同一份引用表。现已合并为一次（`ADR-002` 实测的直接副产品）。
- `summarizer.rs` 中真正发送请求的两处 `ureq` 调用此前**一次都没被执行过**
  （本机没有 Ollama），而 `SPEC.md` / `SECURITY.md` 把「不把代码送到外部」
  声明为**只由测试兜底**——那条防线是空的。
  这类失效的症状是「AI 摘要静默返回 `None`」：界面上只会少一块内容，没有报错，
  因此可以长期潜伏。现已由上述集成测试覆盖。
- 测试本身也验证过**会失败**：用 5 个探针逐个破坏被测逻辑
  （尾斜杠拼接 / 取值字段名 / 空响应过滤 / 出网 body 注入绝对路径 / 报错文案），
  每一步都有对应用例变红。

### Known limitations

- **「省了多少毫秒」在本机无法可靠测量**：同一方案在同一轮 A/B 内两次采样差 2.7 倍
  （543ms 与 203ms），**方案间的差异小于方案内的抖动**。干净轮测得 55%、加载轮测得 32%。
  因此本次**不承诺任何百分比**，验收标准只放在确定性的子进程次数上。
  要拿到可信的毫秒收益，需要在有真实大仓库且负载可控的环境里复测。
- **本地 AI 层仍无真实模型验证**：P-07 覆盖的是**我们这一侧**的 HTTP 路径
  （stub 的响应形状是我们自己写的），P-08 的 `summarizer_contract` 已把响应形状换成
  **官方文档逐字示例**，于是字段名写错能被测出来。但**输入来自文档，不是一台真的 Ollama**：
  证明不了某个具体版本的实际行为与文档一致（文档与实现之间仍有差距）。
  `SPEC.md` US-7 该项仍是 `[待实现]` —— 截至本版本**一次真实模型调用都没有发生过**。
- **音视频播放仍未实现**（`US-3` 剩余）：P-10 只做「看」，不做「播」。
  图片走 `<img>` 的 data URL，声音与视频需要 `<audio>` / `<video>` 与一套不同的
  边界（时长、封包探测、是否允许外挂解码器），因此 `BlobKind` 里**没有**
  audio / video 变体 —— 这类文件当前一律落到字节预览。`SPEC.md` 该项仍是 `[待实现]`
- **文件类型判据是魔法字节，不是扩展名**：`.svg` 里是 PNG 会按 PNG 显示，
  反之亦然（P-10 有对应用例）。这是刻意的 —— 仓库里的扩展名不可信
- **本机无法安装 Ollama**，故上述缺口只能靠「文档契约 + 回环 stub」逼近，
  无法在本环境内闭合。**没有**改用任何公网模型端点来绕过它：
  那需要放宽 `validate_endpoint` 的回环限制，等于把本版本新增的第 4 层出网缓解作废，
  且会把真实的仓库内容送到未经审核的第三方。
- **未签名**：macOS 未公证、Windows 未签名，安装时会有系统警告 —— 与 v0.2.0 相同，
  缺的是证书，不是流程。产物一律是 **draft**，需人工点发布才对外可见
- **图片的实际渲染未做自动化验证**：core 侧只验了「字节往返一致」且夹具是合法 PNG，
  浏览器真把它画出来仍需人工 `pnpm tauri dev` 看一眼
- **`productName` 仍是 `repoprism-app`**：安装包与窗口标题用的是这个旧名
  （`AGENTS.md` 规定命名由人类主导，未擅自改）

## [0.2.0] - 2026-10-09

`004` + `005` 两个批次的内容。**这是本仓库的首次实际发布**：`0.1.0` 的记录保留在下方，
但它从未打过 tag，也没有产出过任何安装包——第一个可下载的版本是 v0.2.0。

### Added

- **本地 AI 摘要层**（`crates/repo-prism-core/src/summarizer.rs`）
  - `OllamaSummarizer` 实现 `Summarizer` trait，接入用户自己的本地模型服务
  - **只允许 `http://` + 回环地址**（`localhost` / `127.0.0.1` / `[::1]`）；
    校验解析出 host 后精确比对，拒绝 `http://localhost.evil.com`、
    `http://localhost@evil.com` 这类只在前缀上像 localhost 的写法
  - 只发送文件的**相对路径与规则结果**；不发送仓库路径、remote URL、diff 正文或文件内容
  - 默认关闭；设置持久化到用户配置目录（读取失败回默认值）
- **提交级 AI 分析**：提交详情面板的「AI 分析此提交」按钮，复用同一摘要器
- **AI 设置面板**：endpoint / model / 启用开关 + 测试连接（只测不存）
- **MCP 工具扩展**：新增 `repoprism_analyze` 与 `repoprism_remote`，工具数 3 → 5
- **提交列表虚拟滚动**：行高 48px、overscan 8；300 条提交下渲染行数 < 80
- **`repoprism_analyze` 走带行数统计的规则路径**：桌面端与 MCP 的
  `mass-deletion` 规则现在真正生效（此前 `from_status` 不带行数，该规则恒不命中）
- **发布产物新增 MCP 二进制**：`release.yml` 增补 `mcp-binaries` job，
  与 CLI 一样出四个目标的 `repoprism-mcp-*`（此前只发桌面安装包与 CLI）

### Changed

- `analyze_changes` 在行数统计失败时**降级为纯路径规则**，而不是让整个分析报错
- `ureq` 关闭默认特性（不带 TLS）：回环地址上的 https 无实际用途，
  关掉可整棵移除 `rustls` / `ring` / `webpki` 依赖树
- **`ci.yml` 的 rust job 在 ubuntu 上补装 Tauri Linux 系统依赖**
  （WebKitGTK / GTK / libsoup 等），并显式 `fail-fast: false`

### Fixed

- **CI 在 ubuntu 上一直是红的**（2026-10-07 起 5 次运行全部失败，含 `004` / `005` 两批）。
  失败点是 ubuntu leg 的 `cargo clippy --workspace`（exit 101）：它会连 `src-tauri`
  一起检查，而该 job 从未安装 Linux 系统库。macOS / Windows 的系统 SDK 自带等价物，
  所以只有 ubuntu 红；又因矩阵默认 `fail-fast`，一个腿红掐掉另两个腿，
  日志里只剩 `cancelled`，把问题掩盖了 5 次运行。详见 `ROADMAP.md` 的风险清单

### Security

- 新增威胁 7「代码被发往外部服务」及其三层缓解（真解析 host / 收窄 scheme 与依赖 /
  默认关闭且只送最小内容），见 `SECURITY.md`
- **明确记录**：只读扫描器**看不见 HTTP 调用**，出网闸门只由 `summarizer.rs`
  的单元测试兜底 —— 这是本规格里唯一不靠静态扫描的安全约束

### Known limitations

- **本地 AI 层没有端到端验证**：校验与 prompt 构造有 13 个单测，
  但本机未安装 Ollama，**一次真实的模型调用都没有发生过**（HTTP 路径未经运行验证）
- 虚拟滚动的区间计算有断言覆盖，但真实滚动帧率未测量（需 GUI）
- 其余同 v0.1.0：未签名、UI 接线无自动化测试、MCP 未与真实客户端联调
- **`release.yml` 的第一次实机运行就是 v0.2.0 这次** —— 结果是 **Status Success**
  （9m 2s，12 个 job 腿全部完成）。但产物是 **draft，人工验收前不会对外可见**，
  且 draft 的附件清单无法从仓库外核验（匿名访问看不到），需登录确认「11 个附件」齐全
- **GitHub Actions 的 Node 20 弃用告警**：首跑报出 12 条 warning，多个 action 仍面向
  Node 20、被强制跑到 Node 24。仅告警，但升版前必须逐一确认新版本号存在

## [0.1.0] - 2026-10-09

首个可发布版本。

### Added

- **核心读取层**（`repo-prism-core`，唯一允许调用 Git 的 crate）
  - `RepoSnapshot`：当前分支、HEAD、标签、分支列表、变更分组
  - 上游跟踪 ahead / behind，与工作区状态共用同一次 `git status` 子进程
  - 提交图数据（父子关系、refs 附着）
  - 提交详情与 Diff：统一 / 并排两种布局，含 Git 原始行号
  - 变更分析与风险标记：10 条纯本地启发式规则 + `Summarizer` trait（默认 Noop）
  - `origin` remote 解析（HTTPS / SSH，GitLab 子组路径）
- **桌面应用**（Tauri 2 + React 19）：提交图、分支标签、变更分组与风险角标、
  提交详情与 Diff、外部工具一键跳转
- **CLI**（`repoprism`）：`inspect` / `commits` / `detail` / `skill`，
  所有 `--json` 输出共用 `{schema_version, tool, tool_version, data}` 信封
- **MCP Server**（`repoprism-mcp`）：stdio + JSON-RPC 2.0，
  三个只读工具 `repoprism_inspect` / `repoprism_commits` / `repoprism_detail`
- **Agent Skill**：内联进 CLI 二进制，`repoprism skill --path` 展开到工具自己的缓存目录
- **外部集成**：GitDiagram / GitIngest / DeepWiki / GitHub.dev / 仓库主页
- **发布链路**：CI 四平台矩阵 + 只读扫描自检 + 性能门禁；tag 触发的 release workflow
- **文档**：`SPEC.md`（US-1~US-10 需求来源）、`SECURITY.md`、`ROADMAP.md`、
  `AGENTS.md`（只读宪法）、`ADR/001`（用系统 Git 而非 libgit2）

### Security

- **只读宪法**：核心层零写操作，CI 用 `scripts/read-only-guard.sh` 静态扫描把关，
  四层校验：Git 调用门槛 + 动词白名单 + 危险选项黑名单（含 `--textconv` / `--filters`）
  + 全局写动词黑名单
- Diff 一律显式传 `--no-textconv`，不触发仓库自定义的转换器
- 不调用 `git lfs`，LFS 只按文本读取指针
- 二进制文件只标记、不读取内容
- Diff 以文本节点渲染，不使用 `dangerouslySetInnerHTML`
- 截断永远显式标记（原始 patch 2 MiB / 结构化 5000 行），不静默丢弃

### Known limitations

- **未做代码签名**：macOS 未公证、Windows 未签名，安装时会有系统警告；
  发布产物为 draft，需人工确认
- **release workflow 尚未在 GitHub 上实际执行过**
- UI 接线层（`App ↔ invoke`）无自动化测试，需人工 `pnpm tauri dev` 确认
- MCP Server 未与真实 Claude Desktop / Cursor 客户端联调
