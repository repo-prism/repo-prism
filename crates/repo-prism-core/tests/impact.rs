//! impact（历史共变）集成测试（US-11 / 施工图分区 B4）。
//!
//! 四类：共变正确性、负例参数、只读不变量、性能预算。

mod common;

use common::TempRepo;
use repo_prism_core::{Git, ImpactQuery, MAX_SAMPLE_SHAS};

/// 共变：A 与 B 同改两次、A 与 C 同改一次、B 与 D 同改一次。
/// 以 A 查询时，B 的共变次数应大于 C 与 D。
#[test]
fn co_change_ranks_frequently_changed_neighbors_higher() {
    let repo = TempRepo::new("impact-covary");
    // 提交 1：A + B
    repo.write("a.rs", "1");
    repo.write("b.rs", "1");
    repo.commit_at("c1 ab", "2020-01-01T00:00:00+00:00");
    // 提交 2：A + B
    repo.write("a.rs", "2");
    repo.write("b.rs", "2");
    repo.commit_at("c2 ab", "2020-01-02T00:00:00+00:00");
    // 提交 3：A + C
    repo.write("a.rs", "3");
    repo.write("c.rs", "1");
    repo.commit_at("c3 ac", "2020-01-03T00:00:00+00:00");
    // 提交 4：B + D（不碰 A）
    repo.write("b.rs", "3");
    repo.write("d.rs", "1");
    repo.commit_at("c4 bd", "2020-01-04T00:00:00+00:00");

    let git = Git::open(repo.path()).unwrap();
    let q = ImpactQuery::validate(vec!["a.rs".into()], 200, 20).unwrap();
    let report = git.impact(&q).unwrap();

    assert_eq!(report.method, "temporal-co-change");
    assert_eq!(report.window_commits, 4, "窗口内扫描了全部 4 个提交");
    let b = report.neighbors.iter().find(|n| n.path == "b.rs").unwrap();
    let c = report.neighbors.iter().find(|n| n.path == "c.rs").unwrap();
    assert_eq!(b.co_changes, 2);
    assert_eq!(c.co_changes, 1);
    assert!(b.co_changes > c.co_changes);
    // 查询路径自身不进邻居
    assert!(!report.neighbors.iter().any(|n| n.path == "a.rs"));
    // d.rs 只和 b 同现、从不和 a 同现，不应出现
    assert!(!report.neighbors.iter().any(|n| n.path == "d.rs"));
    // 采样 sha 有上界
    assert!(b.sample_shas.len() <= MAX_SAMPLE_SHAS);
    assert!(!b.sample_shas.is_empty());
}

/// 负例：非法参数返回错误而不是 panic。
#[test]
fn invalid_params_are_errors_not_panics() {
    assert!(ImpactQuery::validate(vec![], 200, 20).is_err());
    assert!(ImpactQuery::validate(vec!["".into()], 200, 20).is_err());
    assert!(ImpactQuery::validate(vec!["--all".into()], 200, 20).is_err());
    let too_many: Vec<String> = (0..51).map(|i| format!("f{i}.rs")).collect();
    assert!(ImpactQuery::validate(too_many, 200, 20).is_err());
    // window/top 越界会被 clamp，而不是报错
    let q = ImpactQuery::validate(vec!["a.rs".into()], 9999, 0).unwrap();
    assert_eq!(q.window, repo_prism_core::MAX_WINDOW);
    assert_eq!(q.top, 1);
}

/// 只读不变量：调用 impact 前后，HEAD 与 .git 目录文件清单不变。
#[test]
fn impact_does_not_mutate_repository() {
    let repo = TempRepo::new("impact-readonly");
    repo.write("a.rs", "1");
    repo.write("b.rs", "1");
    repo.commit("ab");

    let head_before = repo.head_sha();
    let gitdir_before = list_git_files(repo.path());

    let git = Git::open(repo.path()).unwrap();
    let q = ImpactQuery::validate(vec!["a.rs".into()], 200, 20).unwrap();
    let _ = git.impact(&q).unwrap();

    assert_eq!(repo.head_sha(), head_before, "HEAD 被改动");
    assert_eq!(
        list_git_files(repo.path()),
        gitdir_before,
        ".git 目录被改动"
    );
}

/// 性能：在 200 提交窗口内完成共变查询（与现有 perf 门禁同风格，用宽松墙钟上限
/// 防 CI 抖动，真正稳定的门禁是只读与正确性断言）。
#[test]
fn impact_within_200_commit_window_is_fast() {
    let repo = TempRepo::new("impact-perf");
    repo.seed_fast_import(220);
    let git = Git::open(repo.path()).unwrap();
    let q = ImpactQuery::validate(vec!["f.txt".into()], 200, 20).unwrap();
    let start = std::time::Instant::now();
    let report = git.impact(&q).unwrap();
    let elapsed = start.elapsed();
    assert!(report.window_commits <= 200);
    assert!(
        elapsed.as_secs() < 5,
        "impact took {:?}, expected < 5s",
        elapsed
    );
}

/// 列出 .git 下所有文件的相对路径（用于只读不变量比对）。
fn list_git_files(repo: &std::path::Path) -> Vec<String> {
    let gitdir = repo.join(".git");
    let mut files = Vec::new();
    fn walk(dir: &std::path::Path, base: &std::path::Path, out: &mut Vec<String>) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    walk(&p, base, out);
                } else {
                    out.push(
                        p.strip_prefix(base)
                            .unwrap_or(&p)
                            .to_string_lossy()
                            .to_string(),
                    );
                }
            }
        }
        out.sort();
    }
    walk(&gitdir, &gitdir, &mut files);
    files
}
