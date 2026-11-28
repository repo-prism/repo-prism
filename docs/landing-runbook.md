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

1. 注册 / 登录 npm 账号：<https://www.npmjs.com/signup>
2. 创建免费组织 scope `@repoprism`（npm → Organizations → Create），或直接用个人账号发布无 scope 主包 `repoprism-mcp`，平台包用 `@repoprism/*` 则需组织。
3. 生成 **Automation Token**：npm → Access Tokens → Generate New Token → 选 **Automation**（可 publish），复制保存。
4. 写入 GitHub 仓库 Secret：仓库 → Settings → Secrets and variables → Actions → New repository secret：
   - Name：`NPM_TOKEN`
   - Value：上一步的 token
5.（可选）创建 Environment `npm-release` 并配 required reviewers，给发布再加一道人工闸门。

验证：
```bash
npm whoami    # 应显示你的账号
npm view repoprism-mcp version   # 应 404（尚未发布）
```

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
npm view repoprism-mcp dist-tags.latest        # 应为 0.5.0
npx -y repoprism-mcp <<'EOF'
{"jsonrpc":"2.0","id":1,"method":"tools/list"}
EOF
# 应列出 7 个工具
```

发错版本用 `npm deprecate repoprism-mcp@0.5.0 "use 0.5.1"`，**不要 unpublish**。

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
