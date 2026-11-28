//! TASK-023 验收：真实 git 仓库上的文件热度聚合。
//! 关键断言：`hotspots()` 恰好 1 次子进程，且不污染 `snapshot()`。

use repo_prism_core::Git;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempRepo(PathBuf);
impl TempRepo {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("rp-hot-{nanos}-{seq}"));
        fs::create_dir_all(&p).unwrap();
        let r = Self(p);
        r.git(&["init"]);
        r.git(&["config", "user.name", "Hot Test"]);
        r.git(&["config", "user.email", "hot@test.local"]);
        r
    }
    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .args(["-c", "init.defaultBranch=main", "-C"])
            .arg(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).to_string()
    }
}
impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn hotspots_aggregate_commits_and_lines() {
    let repo = TempRepo::new();
    fs::write(repo.0.join("a.txt"), "one\n").unwrap();
    fs::write(repo.0.join("b.txt"), "b\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "c1"]);

    fs::write(repo.0.join("a.txt"), "one\ntwo\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "c2"]);

    let git = Git::open(&repo.0).unwrap();
    let spots = git.hotspots(0).unwrap();
    let a = spots.iter().find(|s| s.path == "a.txt").unwrap();
    assert_eq!(a.commits, 2, "a.txt 在两个提交里都被改过");
    assert!(a.additions >= 2);
    assert!(!a.last_active.is_empty());
    let b = spots.iter().find(|s| s.path == "b.txt").unwrap();
    assert_eq!(b.commits, 1);
    assert_eq!(spots[0].path, "a.txt", "按提交数降序");
}

#[test]
fn hotspots_limit_and_spawn_contract() {
    let repo = TempRepo::new();
    fs::write(repo.0.join("a.txt"), "x\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "c1"]);

    let git = Git::open(&repo.0).unwrap();
    let before = git.spawns();
    git.snapshot().unwrap();
    assert_eq!(git.spawns() - before, 2, "snapshot 仍是 2 次");

    let before = git.spawns();
    let spots = git.hotspots(5).unwrap();
    assert_eq!(git.spawns() - before, 1, "hotspots 恰好 1 次子进程");
    assert!(spots.len() <= 5);
}

#[test]
fn hotspots_on_empty_history_returns_empty() {
    let repo = TempRepo::new();
    fs::write(repo.0.join("a.txt"), "x\n").unwrap();
    // 不提交：没有历史
    let git = Git::open(&repo.0).unwrap();
    assert!(git.hotspots(0).unwrap().is_empty());
}
