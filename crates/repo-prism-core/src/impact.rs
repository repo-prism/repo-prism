//! 影响面估计：基于**历史共变**（temporal co-change）。
//!
//! # 它回答什么 / 不回答什么
//!
//! 它回答：「过去常被同一个提交一起修改的文件有哪些」。这是从 `git log`
//! 里读出来的**共现频率**，是一个只读、可解释的代理指标。
//!
//! 它**不**回答：「调用链、类型引用、接口依赖」——那需要语义依赖图，
//! 本项目明确不做（见 SPEC.md 的非目标）。把它当成 blast radius 的精确
//! 替代品是误用；工具描述与 skill 文案都必须显式声明这一点。
//!
//! # 只读实现
//!
//! 只经 [`Git::run_bytes`] 发一条 `git log --all --name-only -z -- <paths>`：
//! `log` 在 CI 只读白名单内，`--name-only` 不是危险选项，`--` 分隔符保证
//! 以 `-` 开头的路径被当作路径而非选项。解析与聚合都是纯函数，不碰 Git。

use crate::git::Git;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 单次查询的默认/边界参数。与 MCP inputSchema 的 default/min/max 对齐。
pub const DEFAULT_WINDOW: usize = 200;
pub const MAX_WINDOW: usize = 500;
pub const DEFAULT_TOP: usize = 20;
pub const MAX_TOP: usize = 50;
/// 查询路径上限。防止一次塞入过多路径撑爆命令行。
pub const MAX_PATHS: usize = 50;
/// 每个邻居保留的采样提交 sha 数量。
pub const MAX_SAMPLE_SHAS: usize = 3;

/// 影响面查询入参。`paths` 必须已校验：非空、不以 `-` 开头、条数受限。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactQuery {
    pub paths: Vec<String>,
    pub window: usize,
    pub top: usize,
}

/// 一个共变邻居。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Neighbor {
    /// 相对仓库根的路径。
    pub path: String,
    /// 在 `window` 个提交窗口内与查询路径共同出现的次数。
    pub co_changes: usize,
    /// 采样的提交 sha（最多 [`MAX_SAMPLE_SHAS`] 个），便于人工追溯。
    pub sample_shas: Vec<String>,
}

/// 影响面报告。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactReport {
    /// 校验后实际参与查询的路径。
    pub queried_paths: Vec<String>,
    /// 实际扫描的提交数（不超过 `window`）。
    pub window_commits: usize,
    /// 按共变次数降序排列的邻居（不含查询路径自身）。
    pub neighbors: Vec<Neighbor>,
    /// 方法标识，固定为 `temporal-co-change`。用 `String` 而非 `&'static str`
    /// 是为了让 serde 能从 owned JSON 反序列化（契约探针需要）。
    pub method: String,
    /// 是否因窗口/路径/top 上限而截断。
    pub truncated: bool,
}

impl ImpactQuery {
    /// 校验并归一化入参。返回规范化的查询，非法参数返回错误而非 panic。
    pub fn validate(mut paths: Vec<String>, window: usize, top: usize) -> Result<Self> {
        // 去重且保序。
        let mut seen = std::collections::HashSet::new();
        paths.retain(|p| {
            let trimmed = p.trim();
            !trimmed.is_empty() && seen.insert(trimmed.to_string())
        });
        // retain 不改内容，这里统一 trim。
        for p in paths.iter_mut() {
            *p = p.trim().to_string();
        }
        if paths.is_empty() {
            bail!("至少需要一个非空的文件路径");
        }
        if paths.len() > MAX_PATHS {
            bail!("查询路径过多：{} > {}", paths.len(), MAX_PATHS);
        }
        for p in &paths {
            if p.starts_with('-') {
                bail!("路径不能以 '-' 开头：{p}");
            }
        }
        Ok(Self {
            paths,
            window: window.clamp(1, MAX_WINDOW),
            top: top.clamp(1, MAX_TOP),
        })
    }
}

impl Git {
    /// 估计改动 `q.paths` 的潜在影响面（历史共变）。
    ///
    /// 只读：一次 `git log --all --name-only -z -n<window>`，不改仓库状态。
    pub fn impact(&self, q: &ImpactQuery) -> Result<ImpactReport> {
        // 关键：不能给 git log 传 `-- <paths>` pathspec。实测（施工图分区 B）表明
        // 带 pathspec 时 `--name-only` 只列出匹配的那一个路径，共变文件会消失，
        // 于是算不出邻居。正确做法是取最近 window 个提交的**全部**文件名，
        // 再在纯函数里按「该提交是否触及查询路径」筛选与聚合。
        // %x1e 放在 sha **之前**作为记录起始符：git log 输出形如
        //   \x1e<sha>\0\n<path1>\0<path2>\0\x1e<sha2>\0\n...
        // 命令只经 run_bytes 发出，全是只读参数，逐项传参不经 shell。
        let fmt = "--format=%x1e%H";
        let n = format!("-n{}", q.window);
        let args: Vec<&str> = vec!["log", "--all", fmt, "--name-only", "-z", &n];

        let raw = self
            .run_bytes(&args)
            .context("git log for impact analysis failed")?
            .unwrap_or_default();
        let records = parse_log_name_only(&raw);

        let query_set: std::collections::HashSet<&str> =
            q.paths.iter().map(|s| s.as_str()).collect();
        let (neighbors, truncated_by_top) = aggregate_co_changes(&records, &query_set, q.top);

        let window_commits = records.len();
        let truncated = truncated_by_top || window_commits >= q.window;

        Ok(ImpactReport {
            queried_paths: q.paths.clone(),
            window_commits,
            neighbors,
            method: "temporal-co-change".to_string(),
            truncated,
        })
    }
}

/// 解析 `git log --format=%x1e%H --name-only -z -- <paths>` 的原始输出。
///
/// 每条记录以 `\x1e` 起始，形如：`\x1e<sha>\0\n<path1>\0<path2>\0`。
/// `-z` 让路径以 NUL 结尾，因此含空格/换行的路径也不会被拆错。
/// 返回 `(sha, 该提交改动的路径列表)`。这是**纯函数**，可独立单测，不涉及 Git 调用。
pub fn parse_log_name_only(raw: &[u8]) -> Vec<(String, Vec<String>)> {
    let text = String::from_utf8_lossy(raw);
    let mut out = Vec::new();
    // 每条记录以 \x1e 起始，首段是空的前导段。
    for record in text.split('\x1e').skip(1) {
        // 结构：<sha>\0\n<files...>。先按 \0 切出 sha（紧跟在 \x1e 后）。
        let mut segs = record.split('\0');
        let sha = segs.next().unwrap_or("").trim().to_string();
        if sha.is_empty() {
            continue;
        }
        // 剩余段以 `\n` 开头（git 在 format 与文件列表间插入），
        // 其后是 NUL 分隔的文件名。
        let files: Vec<String> = segs
            .flat_map(|seg| seg.split('\n'))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        out.push((sha, files));
    }
    out
}

/// 从共变记录里聚合邻居：统计每个「非查询路径」与查询路径同现的提交数，
/// 采样最多 [`MAX_SAMPLE_SHAS`] 个 sha，按次数降序、路径升序取前 `top`。
/// 纯函数。
fn aggregate_co_changes(
    records: &[(String, Vec<String>)],
    query_set: &std::collections::HashSet<&str>,
    top: usize,
) -> (Vec<Neighbor>, bool) {
    // path -> (共变次数, 采样 sha 列表)
    let mut counts: HashMap<String, (usize, Vec<String>)> = HashMap::new();
    for (sha, files) in records {
        let touches_query = files.iter().any(|f| query_set.contains(f.as_str()));
        if !touches_query {
            continue;
        }
        for f in files {
            if query_set.contains(f.as_str()) {
                continue;
            }
            let entry = counts.entry(f.clone()).or_insert((0, Vec::new()));
            entry.0 += 1;
            if entry.1.len() < MAX_SAMPLE_SHAS {
                entry.1.push(sha.clone());
            }
        }
    }

    let mut neighbors: Vec<Neighbor> = counts
        .into_iter()
        .map(|(path, (co_changes, sample_shas))| Neighbor {
            path,
            co_changes,
            sample_shas,
        })
        .collect();
    // 次数降序；次数相同按路径升序，保证输出稳定可测。
    neighbors.sort_by(|a, b| {
        b.co_changes
            .cmp(&a.co_changes)
            .then_with(|| a.path.cmp(&b.path))
    });
    let truncated = neighbors.len() > top;
    neighbors.truncate(top);
    (neighbors, truncated)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn parse_handles_multiple_records_and_nul_separated_names() {
        // 真实格式：\x1e<sha>\0\n<file1>\0<file2>\0
        let raw = b"\x1eaaa111\0\nconfig.rs\0main.rs\0\x1ebbb222\0\nconfig.rs\0lib.rs\0";
        let records = parse_log_name_only(raw);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].0, "aaa111");
        assert_eq!(records[0].1, vec!["config.rs", "main.rs"]);
        assert_eq!(records[1].0, "bbb222");
        assert_eq!(records[1].1, vec!["config.rs", "lib.rs"]);
    }

    #[test]
    fn parse_ignores_empty_records() {
        let records = parse_log_name_only(b"\x1e\x1e\0\n\x1eaaa111\0\nf.rs\0");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].0, "aaa111");
    }

    #[test]
    fn validate_rejects_empty_dash_and_dedups() {
        assert!(ImpactQuery::validate(vec![], 200, 20).is_err());
        assert!(ImpactQuery::validate(vec!["".into()], 200, 20).is_err());
        assert!(ImpactQuery::validate(vec!["--all".into()], 200, 20).is_err());
        let q = ImpactQuery::validate(
            vec![" a.rs ".into(), "a.rs".into(), "b.rs".into()],
            999,
            999,
        )
        .unwrap();
        assert_eq!(q.paths, vec!["a.rs", "b.rs"]);
        assert_eq!(q.window, MAX_WINDOW);
        assert_eq!(q.top, MAX_TOP);
    }

    #[test]
    fn co_change_counts_and_excludes_query_paths() {
        let records = vec![
            ("s1".into(), vec!["a.rs".into(), "b.rs".into()]),
            ("s2".into(), vec!["a.rs".into(), "b.rs".into()]),
            ("s3".into(), vec!["a.rs".into(), "c.rs".into()]),
            ("s4".into(), vec!["x.rs".into(), "y.rs".into()]), // 不碰查询路径，忽略
        ];
        let query: std::collections::HashSet<&str> = ["a.rs"].into_iter().collect();
        let (neighbors, truncated) = aggregate_co_changes(&records, &query, 20);
        assert!(!truncated);
        assert_eq!(neighbors.len(), 2);
        assert_eq!(neighbors[0].path, "b.rs");
        assert_eq!(neighbors[0].co_changes, 2);
        assert_eq!(neighbors[1].path, "c.rs");
        assert_eq!(neighbors[1].co_changes, 1);
        assert!(!neighbors.iter().any(|n| n.path == "a.rs"));
    }
}
