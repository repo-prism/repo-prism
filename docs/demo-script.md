# 15 秒演示脚本

> 无需网络、无需 API Key。录制时把下面三段依次执行，每段之间留 1 秒。
> 可用于生成 GIF/MP4，或直接在 PR / 渠道提交里贴终端输出。

## 段 1：一条命令启动（npx）

```bash
npx -y @repoprism/mcp <<'EOF'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
EOF
```

画面要点：`initialize` 返回 `serverInfo.name = repoprism-mcp`、`version = 0.7.0`；
`tools/list` 列出 12 个工具，包含新增的 `repoprism_workspace` / `repoprism_sessions` /
`repoprism_review_pack` / `repoprism_blame` / `repoprism_hotspots`。

## 段 2：影响面调用（历史共变）

```bash
npx -y @repoprism/mcp <<'EOF'
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"repoprism_impact","arguments":{"path":".","files":["README.md"],"window":50,"top":5}}}
EOF
```

画面要点：返回 `method: temporal-co-change`、`neighbors` 含历史上与 README 同改过的文件。

## 段 3：Claude Code 插件安装（可选，需 claude CLI）

```bash
claude plugin marketplace add https://github.com/repo-prism/repo-prism
claude plugin install repo-prism@repo-prism
claude plugin list
```

画面要点：`repo-prism` 出现在已安装插件列表。

## 录制提示

- 终端字体调至 14–16px，深色背景，隐藏无关窗口。
- `npx -y` 首次会解析包，录制前先跑一次预热，避免卡在下载提示。
- 若只交付静态物料，把三段输出保存为 `docs/demo-output.txt` 随 PR 附上即可。
