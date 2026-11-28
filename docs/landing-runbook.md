# RepoPrism 落地执行手册（W5–W8）

> 本手册把「已由 AI 完成的代码改动」与「需要维护者本人操作的步骤」分开。
> 代码层全部完成并通过本地闸门；需要账号/凭据/人工判断的步骤在下方逐步列出。

---

## 第一部分：已完成（代码层，已本地验证）

| 工作包 | 内容 | 本地验证 |
|---|---|---|
| G0 核查 | npm 包名确权（`@repo-prism/mcp-server` 被他人占用，弃用）；Smithery 关停结论 | npm registry API + 官方公告 |
| WP1 npm 分发 | LICENSE、主包 launcher、4 平台包、release artifact、`npm-publish.yml`、版本闸门三→八处、CI 冒烟、README 三客户端配置 | 版本闸门双向验证、`npm pack --dry-run`、launcher stdio 握手返回 7 tools |
| WP2 impact 能力 | `impact.rs` 历史共变、只读实现、4 类集成测试、契约、`tools/list` 注册为第 7 个工具、SPEC US-11 | 4+4 测试全绿、只读不变量、契约逐字节比对、tools/list=7、真实调用非空 |
| WP3 插件 | `repo-prism-plugin/`（plugin.json / .mcp.json / 两个 SKILL.md）、`marketplace.json` | 结构静态校验、真 MCP 调用链（inspect→analyze→impact→commits） |
| WP4 物料 | CHANGELOG 0.5.0、docs/RELEASE.md、渠道文案、演示脚本、度量基线 | 前端 165 测试全绿（含 wire 契约）、clippy 三 crate 无 warning |

**统一版本：0.5.0**（八处声明 + Cargo.lock 一致）。**能力诚实**：全文无 `prevent` / 依赖图 / 遗漏依赖检测等夸大表述残留。

---

## 第二部分：需要你本人操作（按顺序，不可颠倒）

### 步骤 1 · 验收代码 PR

代码已推到分支 `feat/npm-distribution-and-impact`（或见实际 PR 链接）。

- [ ] 打开 PR，确认 CI 全绿（read-only-guard / rust 三平台 / perf / frontend / npm-smoke）
- [ ] 人工过一遍 3 个关键文件：`crates/repo-prism-core/src/impact.rs`、`npm/launcher/launcher.js`、`.github/workflows/npm-publish.yml`
- [ ] 合并进 `main`

> CI 全绿不等于可发布。这三处一处出错会直接影响用户安装或只读承诺。

### 步骤 2 · npm 确权与凭据（AI 无法代做：需要你的账号）

> ⚠️ **2026-11-28 实测踩坑**：旧手册写的「选 Automation 类型」已过时。npm 现在只发 granular token；
> 若创建时**没勾 Bypass 2FA**，CI 第一次 `npm publish` 就会报 `EOTP`（要求一次性口令），而 CI 无法交互输入 OTP。
> 下面的步骤 3 是已验证的正确配置。

1. 注册 / 登录 npm 账号：<https://www.npmjs.com/signup>
2. 创建免费组织 scope `@repoprism`（npm → Organizations → Create）。主包 `@repoprism/mcp` 与 4 个平台包 `@repoprism/mcp-*` 都在这个 scope 下——**主包必须带 scope**（见下方排障 3 的首发悖论）。
3. 生成 **granular access token**（关键：务必勾 Bypass 2FA）：
   npm → 头像 → Access Tokens → **Generate New Token** → **Granular Access Token**，按下面填：

   | 字段 | 取值 |
   |------|------|
   | Token name | `repo-prism-ci` |
   | **Bypass two-factor authentication** | ✅ **必须勾选**（否则 publish 报 EOTP） |
   | Packages and scopes → Permissions | `Read and write (publish and stage)` |
   | Select packages / scopes | 选中 `@repoprism` scope（覆盖主包 @repoprism/mcp 与 4 平台包） |
   | Expiration | 自定义，例如 90 天（到期需轮换） |

   复制生成的 token（页面只显示一次）。

   > 备选（更安全、免长期 token）：**Trusted Publishing (OIDC)**。在 npmjs.com 各包 Settings → Trusted Publisher
   > 绑定 GitHub 组织 `repo-prism` / 仓库 `repo-prism` / 工作流 `npm-publish.yml`；工作流已声明 `id-token: write`，
   > 但需注意 npm CLI ≥ 11.5.1、Node ≥ 22.14，且**新包尚未发布时无法先在网页建 Trusted Publisher**——
   > 因此首发仍走 token 路径，发布成功后可再迁移到 OIDC 并轮换掉 token。

4. 写入 GitHub 仓库 Secret：仓库 → Settings → Secrets and variables → Actions → New repository secret：
   - Name：`NPM_TOKEN`
   - Value：上一步的 token
5.（可选）创建 Environment `npm-release` 并配 required reviewers，给发布再加一道人工闸门。

验证（**无需本地 npm 登录**：发布全程在 GitHub Actions 内完成，用上面写入的 Secret 认证；本地只做只读查询）：
```bash
npm view @repoprism/mcp version   # 应 404（尚未发布）；只读命令，无需登录
```

本地 `npm login` 与否**不影响发布**——本流程从不在本机执行 `npm publish`。只有当你绕过 CI、手动本地发布时才需要本地凭据。工作流已加预检步骤：若 Secret 为空/失效会早失败并给出提示。

### 步骤 3 · 打 tag 触发 release

```bash
git checkout main && git pull
git tag -a v0.5.0 -m "RepoPrism v0.5.0"
git push origin v0.5.0
```

等待 release workflow 跑完（约 9 分钟），确认产出 11 个 draft 文件 + 4 个 `mcp-*` artifact。

### 步骤 4 · 人工验收 draft release

按 `docs/RELEASE.md` §5：装桌面包、跑 CLI、跑 MCP `tools/list`（应 7 个工具）。

### 步骤 5 · 触发 npm 发布

GitHub → Actions → **Publish npm packages** → Run workflow：
- `version`：`0.5.0`
- `run_id`：上一步 release workflow 的 run id（可留空取最近成功）

工作流会下载 4 个二进制 → 组装 → 先发 4 平台包再发主包。完成后验证：

```bash
npm view @repoprism/mcp dist-tags.latest        # 应为 0.5.0
npx -y @repoprism/mcp <<'EOF'
{"jsonrpc":"2.0","id":1,"method":"tools/list"}
EOF
# 应列出 7 个工具
```

#### 排障：publish 报 `EOTP` / `requires a one-time password`

**现象**：预检通过但「Publish 4 platform packages」失败，日志末尾：
```
npm error code EOTP
npm error This operation requires a one-time password from your authenticator.
```
**根因**：`NPM_TOKEN` 是没勾 `Bypass two-factor authentication` 的 token（npm 2026 新规下，
账号级 2FA 会拦截 publish）。CI 是非交互环境，无法输入 OTP。

**修复**（无需改代码）：
1. npmjs.com → 头像 → Access Tokens → 撤销旧 token
2. 重新 Generate New Token → Granular → **勾选 Bypass two-factor authentication**，
   权限 `Read and write (publish and stage)`，scope 覆盖 `@repoprism`
3. 更新仓库 Secret `NPM_TOKEN` 为这个新 token
4. Actions 页重新 Run workflow（填同样 version 与 run_id）

**安全性**：工作流已做**幂等发布**——每个包先用 `scripts/npm-published.sh` 探测（查 version 元数据端点
`GET /<pkg>/<version>`，publish 后即刻可读），已存在则 `SKIP`，不存在才 `publish`。
不要用 `npm view` 探测：它查完整 packument（CDN 传播数分钟），会把刚发成功的版本误判为"未发布"
而重复 publish 报 E403（见排障 4）。无论上次失败在哪个包、留下多少"部分成功"，都能原版本直接重跑，
不会报 `E403 (cannot publish over previously published version)`，也**不需要递增版本号或 deprecate**。

#### 排障 2：主包报 `git ls-remote ssh://git@github.com/npm/launcher.git` / `Permission denied (publickey)`（2026-11-28 第二次实测）

**现象**：预检、4 个平台包都成功（`+ @repoprism/mcp-*@0.5.0`），只有主包 step 失败：
```
npm error code 128
npm error command git --no-replace-objects ls-remote ssh://git@github.com/npm/launcher.git
npm error git@github.com: Permission denied (publickey).
```
**根因**：publish 参数写成裸的 `npm/launcher`，npm 把它当成 GitHub 仓库缩写 `user/repo`
（→ `github.com/npm/launcher`），而不是本地目录路径。平台包路径有 4 段（不符合 shorthand）所以没触发。

**修复（已合入工作流）**：主包改为 `cd npm/launcher && npm publish`，用目录上下文避开 shorthand 解析。
注意：这个坑只在主包（路径恰好两段）出现，且和 token / 2FA 无关——token 此时已验证有效。

**当前 registry 状态（2026-11-28 更新）**：5 个包的 `0.5.0` **全部已发布成功**；`npm view` 短暂 404 属
packument CDN 延迟（见排障 4），不代表发布失败。带修复重跑会 SKIP 全部 5 包并通过验证。

#### 排障 3：主包报 `E403 — You may not perform that action with these credentials`（2026-11-28 第三次实测）

**现象**：预检通过、4 平台包 SKIP，主包 publish 报：
```
npm error code E403
npm error 403 Forbidden - PUT https://registry.npmjs.org/repoprism-mcp - You may not perform that action with these credentials.
```
**根因（首发悖论）**：主包原本是无 scope 名 `repoprism-mcp`。granular token 的 "All Packages" 只授予
*"all packages the user account has access to"*（npm 官方文档原话）——一个**尚未发布、registry 里不存在**的
新包名，账号对它还没有"access"，所以 token 权限覆盖不到 → 首发必 403。
而 `@repoprism` scope 已存在，token 对 scope 的写权限已由 4 个平台包发布成功证实。

**修复（已合入）**：主包改为 scoped 名 **`@repoprism/mcp`**，纳入已授权的 `@repoprism` scope，
scope 内新包自动继承 token 权限。所有安装命令、JSON 配置、文档同步更新。

**好处**：无需重新生成 token（现有 token 对 scope 的权限已验证有效），重跑即可发布主包。

**长期方案**：首发成功后迁移到 Trusted Publishing (OIDC)，彻底免 token（见步骤 2 备选）。

发错版本用 `npm deprecate @repoprism/mcp@0.5.0 "use 0.5.1"`，**不要 unpublish**。

#### 排障 4：publish 成功但验证步骤 `npm view` 报 404、job 判失败（2026-11-28 第四次实测）

**现象**：日志出现 `+ @repoprism/mcp@0.5.0`，但 0.4 秒后 `Verify published package resolves` 的
`npm view` 报 `E404 ... not in this registry`，job exit 1。

**根因（假失败）**：`npm view` 查完整 packument（CDN 传播数分钟），发布后立刻查必然 404。
发布其实成功——`dist-tags.latest=0.5.0`、tarball 带 npm 签名、`npm pack` 可下载。
隐患：幂等探测同样用 `npm view`，重跑会误判未发布→重复 publish→E403。

**修复（已合入）**：新增 `scripts/npm-published.sh` 查 version 元数据端点（即刻可读），
幂等探测与验证步骤全部改用它，验证加 12×10s 有界重试。

**自查（无需登录）**：
```bash
curl -s -o /dev/null -w '%{http_code}\n' https://registry.npmjs.org/@repoprism%2fmcp/0.5.0   # 200 = 已发布
npm view @repoprism/mcp version                                                            # 可能短暂 404，属延迟
npx -y @repoprism/mcp --help                                                               # 真正验证安装
```
结论：用户侧 `npx -y @repoprism/mcp` 安装路径通畅，不受此 CI 误报影响。

### 步骤 6 · 渠道提交（npm 发布后才做）

1. **awesome-mcp-servers**：按 `docs/distribution.md` 的条目行提 PR，描述里自述维护者 + 安装命令 + 能力边界。
2. **MCP Market**：<https://mcpmarket.com/submit> 提交仓库 URL，走 $0 免费队列（4–6 周）。
3. **Smithery**：已核查关停，放弃。

### 步骤 7 · Claude Code 插件真会话验证（需 claude CLI 与付费/本地环境）

本沙箱无 claude CLI，已做静态校验 + 真 MCP 调用链替代。你在有 Claude Code 的机器上验证：

```bash
claude plugin marketplace add https://github.com/repo-prism/repo-prism
claude plugin install repo-prism@repo-prism
# 会话内执行 /repo-prism:check-blast-radius 与 /repo-prism:review-readonly
```

> 注意：官方 directory（`claude.ai/directory/manage`）需付费套餐，与零成本目标冲突，
> 本路径用自建 marketplace，不提交 directory。

---

## 第三部分：回滚与止损

| 场景 | 动作 |
|---|---|
| npm 包发错 | `npm deprecate`，不 unpublish |
| impact 行为异常 | MCP 客户端禁用该工具，其他 6 个不受影响（独立模块） |
| 插件导致会话异常 | `claude plugin disable repo-prism` |
| 目录描述引发误解 | 改描述 + 补"提示而非阻断"声明，不删条目重提 |
| 出现付费要求 | 切 marketplace / 免费队列，不申请预算 |

## 关键提醒

- **顺序红线**：包名确权 → npm 发布 → README 生效 → 插件 → 目录站。先发目录站会在"用户装不上"翻车。
- **零成本红线**：任何付费要求立即走替代方案。
- **只读红线**：impact 只用 `git log`，新增代码不得引入写动词。
