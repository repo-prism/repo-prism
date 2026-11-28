# 度量基线（2026-11-28）

> 指标是结果不是动作。"已提交 PR"不计入成功，只有"PR 合并"才计入。
> 每周五采集一次，频率与目标见落地计划的 K 节。

| 指标 | 基线 | 目标（+4 周） | 采集方式 | 当前证据 |
|---|---|---|---|---|
| npx 首次启动成功率 | 0（无包） | ≥95% | CI npm-smoke + 3 台真实机器 | 本地 launcher 握手已通过（6→7 tools）；线上待 npm 发布后采集 |
| MCP 工具数 | 6 | 7 | tools/list 断言 | **已达成**：本地 tools/list=7，protocol 测试钉住 7 个 |
| GitHub star | 1 | 20+ | `curl api.github.com/repos/repo-prism/repo-prism` | 核查时 stargazers=1 / forks=0 / issues=0 |
| 目录站正确安装命令条目 | 0 | ≥2 | 人工核对 | awesome PR + MCP Market 待提交 |
| 真实用户调用反馈 | 0 | ≥1 | issue / 讨论区 | 尚无 |
| 只读扫描违规数 | 0 | 0 | CI + 本地 guard | **已达成**：guard 自检 + 真实扫描全通过 |

## 采集命令

```bash
# star 数
curl -s https://api.github.com/repos/repo-prism/repo-prism \
  | python3 -c 'import sys,json;d=json.load(sys.stdin);print(d["stargazers_count"],d["forks_count"],d["open_issues_count"])'

# 工具数（线上包发布后）
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' \
  | npx -y @repoprism/mcp \
  | python3 -c 'import sys,json;[print(len(json.loads(l)["result"]["tools"])) for l in sys.stdin]'
```

## 每周五记录表

| 日期 | star | fork | npx 成功率 | 目录条目 | 用户反馈 | 只读违规 |
|---|---|---|---|---|---|---|
| 2026-11-28 | 1 | 0 | 本地通过/线上待测 | 0 | 0 | 0 |
| | | | | | | |
