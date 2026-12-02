# RepoPrism 插件上架操作手册（G-01）

> 面向**你本人在装有 Claude Code CLI 的机器上执行**。沙箱内没有 `claude` CLI，
> 因此本手册中的命令均未由我实跑；CLI 语法以 [官方文档](https://code.claude.com/docs/en/plugin-marketplaces) 为准，
> 执行时如遇命令变更，以终端 `claude plugin --help` 为准。
>
> 前置状态：`claude plugin validate` 你已实机校验通过（2026-11-29）。

---

## 0. 先选上架路线

| 路线 | 分发对象 | 审核 | 生效速度 | 适合我们 |
|------|---------|------|---------|---------|
| **A. 自建 marketplace（GitHub 托管）** | 能访问仓库的人（公开仓库即所有人） | 无，push 即发布 | 立即 | ✅ **推荐先做** |
| **B. Anthropic 官方 directory** | claude.ai / Cowork / Claude Code 全部用户 | 需付费账号 + portal 审核 | 审核通过后 | 后续再做 |

> 官方 marketplace `claude-plugins-official` **不接受**通过 directory portal 提交；
> 如想进入官方 marketplace，需通过 Anthropic partner contact。路线 B 只能进 directory。

两条路线不冲突，可以先做 A（几分钟内可用），再提交 B。

---

## 1. 上架前检查（在仓库根目录执行）

仓库根目录是含 `.claude-plugin/marketplace.json` 的那一层。当前物料布局：

```text
repo-prism/
├── .claude-plugin/
│   └── marketplace.json          # marketplace 清单（name=repo-prism）
└── repo-prism-plugin/
    ├── .claude-plugin/plugin.json  # 插件清单（name=repo-prism, version=0.7.0）
    ├── .mcp.json                   # npx -y @repoprism/mcp（12 工具）
    └── skills/
        ├── check-blast-radius/SKILL.md
        └── review-readonly/SKILL.md
```

核对项：

- [x] `marketplace.json` 顶层 `name` = `repo-prism`，`owner` 存在，`plugins` 数组非空
- [x] 插件 entry `name` = `repo-prism`，与 `plugin.json` 的 `name` **一致**（不一致会在 install 时报 `Plugin "..." not found`）
- [x] `source` = `"./repo-prism-plugin"` —— 相对路径从 **marketplace root（仓库根）** 算起，不含 `..`，合法
- [x] `plugin.json` version = `0.7.0`，已纳入版本真源（14 处对齐，`pnpm release:dry` 可验证）
- [x] marketplace 名 `repo-prism` 不是官方保留名（保留名如 `claude-plugins-official` 会导致 add 失败）

**强制校验命令**（你已跑过普通 validate，上架前建议补一次严格模式）：

```bash
cd /path/to/repo-prism
claude plugin validate ./repo-prism-plugin --strict   # 插件本体，严格模式
claude plugin validate .                              # 从仓库根校验 marketplace 清单
node scripts/check-versions.mjs                        # 版本真源 14 处 + 12 工具
```

> 严格模式会捕获 manifest 里的额外问题；但 portal 还有 CLI 不检查的额外规则，
> 本地全绿不代表路线 B 一定过审。

---

## 2. 路线 A：自建 marketplace 上架（推荐）

### 2.1 本地端到端演练（不联网、不影响线上）

在仓库根目录执行：

```bash
# 1) 把当前仓库根注册为本地 marketplace
claude plugin marketplace add .

# 2) 安装插件（id 格式：<entry-name>@<marketplace-name>）
claude plugin install repo-prism@repo-prism

# 3) 验证
claude plugin list                       # 应看到 repo-prism@repo-prism  Status: ✔ enabled
claude plugin details repo-prism         # 应列出 2 个 skill

# 4) 会话内实跑两个 skill
/repo-prism:check-blast-radius
/repo-prism:review-readonly
# 若改了插件文件未生效，会话内执行 /reload-plugins
```

会话内也可用斜杠命令完成注册与安装：

```text
/plugin marketplace add .
/plugin install repo-prism@repo-prism
```

### 2.2 推送到 GitHub，正式对外发布

本地演练通过后，**push 到 `main` 即完成发布**（marketplace 文件进仓库即生效，无审核、无表单）。

```bash
git push origin main
```

用户侧安装只需两条命令：

```bash
claude plugin marketplace add repo-prism/repo-prism
claude plugin install repo-prism@repo-prism
```

用户也可以给仓库 URL 代替 shorthand：

```bash
claude plugin marketplace add https://github.com/repo-prism/repo-prism
```

> **HTTPS 回退**：若用户没有 GitHub SSH key，且我们用 `owner/repo` 形式引用 source，
> 让用户设置环境变量后重试：
> ```bash
> CLAUDE_CODE_PLUGIN_PREFER_HTTPS=1 claude plugin install repo-prism@repo-prism
> ```

### 2.3 后续更新与卸载

- **更新**：递增 `plugin.json` 的 `version`（用 `pnpm sync:version` 保持 14 处一致）→ push → 用户执行：
  ```bash
  claude plugin update repo-prism@repo-prism
  ```
  不递增版本的话，用户会看到 `<name> is already at the latest version` 并保留旧副本。
- **自动更新**：自建 marketplace 默认关闭，需用户自行开启。
- **打 release tag**（当其他插件声明版本范围时需要）：在插件目录执行
  ```bash
  cd repo-prism-plugin && claude plugin tag --push
  ```
  生成格式为 `repo-prism--v0.7.0`。注意 Claude Code 只尝试最高的 5 个 tag，且跳过 pre-release。
- **卸载**：
  ```bash
  claude plugin marketplace remove repo-prism
  ```
  该命令会同时卸载该 marketplace 下的插件。

---

## 3. 路线 B：提交 Anthropic 官方 directory

### 3.1 资格

- 需要一个 **付费 claude.ai plan**：
  - Pro / Max / Ultra：从自己账号提交
  - Team / Enterprise：Owner 提交；Enterprise Owner 还可在 Organization settings → Roles 授予成员 Directory 权限
- 需要一个托管插件的 GitHub 仓库（已有：`repo-prism/repo-prism`）

### 3.2 提交

1. 本地严格校验：
   ```bash
   claude plugin validate ./repo-prism-plugin --strict
   ```
2. 打开开发者门户 [claude.ai/directory/manage](https://claude.ai/directory/manage) 提交。
3. 提交前逐项过一遍官方 [pre-submission checklist](https://claude.com/docs/plugins/pre-submission-checklist)；
    portal 有 CLI 不覆盖的额外规则。
4. 组件支持范围：我们的两个 skill 属于 Claude Code-only 组件，**不会**在 claude.ai / Cowork 中加载，
   提交时如被要求说明，按官方 [component support table](https://claude.com/docs/plugins/platform-support) 如实填写。

### 3.3 审核与发布后

- 审核细则见 [Prepare for review](https://claude.com/docs/directory/publish#prepare-for-review)。
- 发布后用户从 directory 安装，插件在 Claude Code 中显示为 `<name>@synced`。
- 更新：push 新版本并等其发布后，用户自动收到；细则见
  [Update a published plugin](https://claude.com/docs/plugins/submit#update-a-published-plugin)。

---

## 4. 排错速查

| 现象 | 原因 | 处理 |
|------|------|------|
| `Plugin "repo-prism" not found in marketplace "repo-prism"` | entry name 与 `plugin.json` 的 name 不一致 | 统一两处 name |
| `The name '<name>' is reserved for official Anthropic marketplaces` | marketplace 名撞官方保留名 | 换名（我们当前 `repo-prism` 安全） |
| `Source path does not exist: ...` | `source` 相对路径不是从 marketplace root 算起 | 确认仓库根含 `.claude-plugin/`，`source` 写 `./repo-prism-plugin` |
| `Path contains ".."` | `source` 含 `..` | 改用从仓库根算起的相对路径 |
| add 成功但装完后工具列表不对 | 安装的是旧版本 / 缓存 | `/reload-plugins` 或重启会话；确认 npm 包 `@repoprism/mcp` 为 0.7.0 |
| 用户装不上且无 SSH key | 默认走 SSH | `CLAUDE_CODE_PLUGIN_PREFER_HTTPS=1` |
| 更新提示 already at latest | 未递增 `plugin.json` version | 用 `pnpm sync:version` 递增后 push |

---

## 5. 上线验收清单（你执行后回填）

- [ ] `claude plugin validate ./repo-prism-plugin --strict` 通过
- [ ] `claude plugin validate .` 通过
- [ ] `claude plugin marketplace add .` + `install repo-prism@repo-prism` 通过
- [ ] `claude plugin list` 显示 `repo-prism@repo-prism` enabled
- [ ] `claude plugin details repo-prism` 列出 2 个 skill
- [ ] `/repo-prism:check-blast-radius` 与 `/repo-prism:review-readonly` 会话内跑通
- [ ] `git push origin main` 后，另一台机器用 `claude plugin marketplace add repo-prism/repo-prism` 可安装
- [ ] （可选）已提交 directory，记录提交时间与审核状态

---

## 6. 官方参考

- Marketplace 创建与分发：<https://code.claude.com/docs/en/plugin-marketplaces>
- 发布与 directory 提交：<https://code.claude.com/docs/en/plugins/publish.md>
- Marketplace 清单字段：<https://code.claude.com/docs/en/plugins/marketplace-reference.md>
- CLI 参考：<https://code.claude.com/docs/en/plugins/cli-reference.md>
- 自建 marketplace 托管与更新：<https://code.claude.com/docs/en/plugins/host-marketplace.md>
